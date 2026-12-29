//! 見張りの系が seriko へ送る乗っている名前の檻。
//!
//! seriko の送り口の代わりに受け皿（[`tap_ready`]・[`tap_send`]）へ積み、回の間で変化の検出の控えを消す。

use super::super::MouseWiring;
use super::super::pointer_test_support::{drain_mouse, world_with_wiring};
use super::char_watch;
use crate::balloon::test_support::capture_logs;
use areka_emo_compose::BindSet;
use areka_emo_present::presenter::ShownSurface;
use areka_interface::seat_ghost::SeatGhost;
use areka_kanade::{KanadeMsg, MouseInput};
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::spawn::{CharWindowMarker, GhostWindowMarker};
use areka_runtime::hit_region::HitRegion;
use areka_seriko::{
    BindResolver, DefaultBinds, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use dola::{TimePoint, TimeSpan};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{MutexGuard, mpsc};
use std::time::Duration;
use wintf::ecs::pointer::PointerState;
use wintf::ecs::world::tick_waker::testing;
use wintf::ecs::{
    FrameTime, PhysicalPoint, Point, SizeI, Window, WindowDragging, WindowHidden, WindowPos,
};

type Sent = (u32, Option<String>, TimePoint);

struct Tap {
    ready: bool,
    sent: Vec<Sent>,
}

thread_local! {
    static TAP: RefCell<Option<Tap>> = const { RefCell::new(None) };
    /// 真なら、どの位置も当たり判定「Swap」（面が替わって絵の当たりが替わった、を作る）。
    static SWAPPED: Cell<bool> = const { Cell::new(false) };
}

/// 受け皿が据わっていれば送り先が在るか（据わっていなければ本物の送り口を引く）。
pub(super) fn tap_ready() -> Option<bool> {
    TAP.with(|t| t.borrow().as_ref().map(|t| t.ready))
}

/// 受け皿が据わっていれば積んで真。
pub(super) fn tap_send(scope: u32, region: &Option<String>, at: TimePoint) -> bool {
    TAP.with(|t| {
        t.borrow_mut()
            .as_mut()
            .map(|t| t.sent.push((scope, region.clone(), at)))
            .is_some()
    })
}

/// 窓の中の x < 50 → Head、50 ≤ x < 100 → Face、それ以外 → 無し。
fn mock(scope: u32, x: i64, y: i64) -> HitRegion {
    let region = if SWAPPED.with(Cell::get) {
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
        surface_point: (x, y),
    }
}

const AT: TimePoint = TimePoint::ZERO;

struct Rig {
    world: World,
    rx: mpsc::Receiver<KanadeMsg>,
    /// 止まりの時計は起こしの期限を預けるので、プロセスに 1 つの起こしの跡を読む他のテストと順に回す。
    _serial: MutexGuard<'static, ()>,
}

/// 受け皿つきの見張り（送り先が在るかは `ready`）。
fn rig(ready: bool) -> Rig {
    let serial = testing::lock();
    SWAPPED.with(|s| s.set(false));
    TAP.with(|t| {
        *t.borrow_mut() = Some(Tap {
            ready,
            sent: Vec::new(),
        })
    });
    let (mut world, rx) = world_with_wiring(mock, Box::new(|| 0));
    world.insert_resource(FrameTime(AT));
    Rig {
        world,
        rx,
        _serial: serial,
    }
}

fn name(n: &str) -> Option<String> {
    Some(n.to_owned())
}

impl Rig {
    /// 画面の `(x, y)` に大きさ 200×300 で置いた偽のキャラ窓と、その子（絵の当たった所）。
    fn window(&mut self, scope: usize, x: i32, y: i32) -> (Entity, Entity) {
        let win = self
            .world
            .spawn((
                Window::default(),
                WindowPos {
                    position: Some(Point { x, y }),
                    size: Some(SizeI {
                        width: 200,
                        height: 300,
                    }),
                    ..Default::default()
                },
                CharWindowMarker { scope },
                GhostWindowMarker {
                    seat: GhostSeatId::FIRST,
                },
                ShownSurface(0),
            ))
            .id();
        let child = self.world.spawn(ChildOf(win)).id();
        (win, child)
    }

    fn point(&mut self, e: Entity, x: i32, y: i32) {
        self.world.entity_mut(e).insert(PointerState {
            client_point: PhysicalPoint::new(x, y),
            ..Default::default()
        });
    }

    fn away(&mut self, e: Entity) {
        self.world.entity_mut(e).remove::<PointerState>();
    }

    fn show(&mut self, win: Entity, surface: u32) {
        self.world.entity_mut(win).insert(ShownSurface(surface));
    }

    fn move_window(&mut self, win: Entity, x: i32, y: i32) {
        self.world.get_mut::<WindowPos>(win).unwrap().position = Some(Point { x, y });
    }

    /// 1 回回し、seriko へ送った名前（時刻抜き）を返す。SHIORI への送りは `shiori` に残す。
    fn run(&mut self) -> Vec<(u32, Option<String>)> {
        self.run_at()
            .into_iter()
            .map(|(scope, region, _)| (scope, region))
            .collect()
    }

    fn run_at(&mut self) -> Vec<Sent> {
        char_watch(&mut self.world);
        self.world.clear_trackers();
        TAP.with(|t| std::mem::take(&mut t.borrow_mut().as_mut().unwrap().sent))
    }

    fn shiori(&mut self) -> Vec<MouseInput> {
        drain_mouse(&self.rx)
    }

    fn wiring(&self) -> &MouseWiring {
        self.world.first_seat_map::<MouseWiring>().unwrap()
    }

    fn anim_region(&self, win: Entity) -> Option<String> {
        self.wiring().hover[&win].anim_region.clone()
    }
}

/// 乗ったら名前を送り、同じ名前の間の移動では送らず、窓の外へ出たら無しを送る。
#[test]
fn enter_move_and_leave_send_names() {
    let mut r = rig(true);
    let (_win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    assert_eq!(r.run(), vec![(0, name("Head"))]);
    r.point(child, 20, 5);
    assert_eq!(r.run(), vec![]);
    r.point(child, 60, 5);
    assert_eq!(r.run(), vec![(0, name("Face"))]);
    r.away(child);
    assert_eq!(r.run(), vec![(0, None)]);
    assert!(r.wiring().hover.is_empty());
}

/// 送る時刻は同じ刻みの `FrameTime`。
#[test]
fn sends_carry_the_frame_time() {
    let mut r = rig(true);
    let at = AT + TimeSpan::try_from(Duration::from_millis(1234)).unwrap();
    r.world.insert_resource(FrameTime(at));
    let (_win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    assert_eq!(r.run_at(), vec![(0, name("Head"), at)]);
}

/// 止めたまま面が替わったら最後の位置で解き直して送る（同じ名前でも送る）。SHIORI の控えと送りは変わらない。
#[test]
fn surface_change_while_still_rechecks_and_leaves_shiori_alone() {
    let mut r = rig(true);
    let (win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    r.run();
    r.shiori();
    let before = r.wiring().hover[&win].clone();

    SWAPPED.with(|s| s.set(true));
    r.show(win, 1);
    assert_eq!(r.run(), vec![(0, name("Swap"))]);
    assert_eq!(r.shiori(), vec![]);
    let after = r.wiring().hover[&win].clone();
    assert_eq!(after.region, before.region);
    assert_eq!(after.client, before.client);
    assert_eq!(after.surface, before.surface);
    assert_eq!(after.screen, before.screen);
    assert_eq!(after.anim_region, name("Swap"));

    r.show(win, 2);
    assert_eq!(r.run(), vec![(0, name("Swap"))], "同じ名前でも送る");
    assert_eq!(r.run(), vec![], "面が替わらなければ送らない");
}

/// 面が替わり窓が動いたら、最後の画面座標を新しい窓の位置で写して解き直す。窓の外なら無し。
#[test]
fn surface_change_with_window_move_maps_by_the_new_position() {
    let mut r = rig(true);
    let (win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    assert_eq!(r.run(), vec![(0, name("Head"))]);

    r.move_window(win, 940, 500);
    r.show(win, 1);
    assert_eq!(
        r.run(),
        vec![(0, name("Face"))],
        "窓の中の x は 1010 − 940 = 70"
    );

    r.move_window(win, 1020, 500);
    r.show(win, 2);
    assert_eq!(r.run(), vec![(0, None)], "窓の中の x は −10（窓の外）");
}

/// ドラッグは窓の中の位置を変えずに窓を動かす。終わった後に面が替わっても、カーソルの下の名前で解き直す。
#[test]
fn surface_change_after_a_drag_rechecks_under_the_cursor() {
    let mut r = rig(true);
    let (win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    assert_eq!(r.run(), vec![(0, name("Head"))]);

    r.world.entity_mut(win).insert(WindowDragging);
    r.move_window(win, 940, 500);
    assert_eq!(r.run(), vec![]);
    // 最後の動きはドラッグの印が外れる回に届く。
    r.move_window(win, 900, 450);
    r.world.entity_mut(win).remove::<WindowDragging>();
    assert_eq!(r.run(), vec![]);

    r.show(win, 1);
    assert_eq!(r.run(), vec![(0, name("Head"))]);
}

/// 窓が隠れたら無しを送り、また見えたら解き直して送る。隠れている間に動いても無しのまま。
#[test]
fn hidden_sends_none_and_shown_again_rechecks() {
    let mut r = rig(true);
    let (win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    r.run();

    r.world.entity_mut(win).insert(WindowHidden);
    assert_eq!(r.run(), vec![(0, None)]);
    r.point(child, 60, 5);
    assert_eq!(r.run(), vec![]);
    r.show(win, 1);
    assert_eq!(r.run(), vec![(0, None)], "隠れている窓の解き直しは無し");

    r.world.entity_mut(win).remove::<WindowHidden>();
    assert_eq!(r.run(), vec![(0, name("Face"))]);
    assert_eq!(r.run(), vec![]);
}

/// メニューの間も、マウスの知らせを閉じた席でも送る（SHIORI へは送らない）。
#[test]
fn sends_while_the_menu_holds_and_the_seat_is_muted() {
    let mut r = rig(true);
    let (_win, child) = r.window(0, 1000, 500);
    {
        let _hold = areka_runtime::hold::engage();
        r.point(child, 10, 5);
        assert_eq!(r.run(), vec![(0, name("Head"))]);
        assert_eq!(r.shiori(), vec![]);
    }
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .set_muted(true);
    r.point(child, 60, 5);
    assert_eq!(r.run(), vec![(0, name("Face"))]);
    assert_eq!(r.shiori(), vec![]);
}

/// 2 つの窓は互いに影響しない。
#[test]
fn two_windows_do_not_affect_each_other() {
    let mut r = rig(true);
    let (w0, c0) = r.window(0, 1000, 500);
    let (w1, c1) = r.window(1, 1300, 500);
    r.point(c0, 10, 5);
    r.point(c1, 60, 5);
    let mut both = r.run();
    both.sort();
    assert_eq!(both, vec![(0, name("Head")), (1, name("Face"))]);

    SWAPPED.with(|s| s.set(true));
    r.show(w0, 1);
    assert_eq!(r.run(), vec![(0, name("Swap"))]);
    assert_eq!(r.anim_region(w1), name("Face"));

    r.world.entity_mut(w1).insert(WindowHidden);
    assert_eq!(r.run(), vec![(1, None)]);
    assert_eq!(r.anim_region(w0), name("Swap"));
}

/// 送り先が無い間は控えを書き換えず記録も出さず、据わった後の次の解きでもう一度決める。
#[test]
fn without_a_sink_the_record_stays_and_nothing_is_logged() {
    let logs_of = |ready: bool| {
        let mut r = rig(ready);
        let (win, child) = r.window(0, 1000, 500);
        r.point(child, 10, 5);
        let mut sent = Vec::new();
        let logs = capture_logs(|| sent = r.run());
        (r, win, child, sent, logs)
    };
    let with_sink = logs_of(true).4;
    let (mut r, win, child, sent, without) = logs_of(false);
    assert_eq!(sent, vec![]);
    assert_eq!(r.anim_region(win), None);
    assert_eq!(without, with_sink);

    TAP.with(|t| t.borrow_mut().as_mut().unwrap().ready = true);
    r.point(child, 20, 5);
    assert_eq!(r.run(), vec![(0, name("Head"))]);
}

/// 本物の送り口: 席のゴーストの seriko の送り手へ送れば控えを書き、送り手が無ければ書かない。
#[test]
fn real_sink_is_looked_up_in_the_seat_ghost() {
    let serial = testing::lock();
    TAP.with(|t| *t.borrow_mut() = None);
    SWAPPED.with(|s| s.set(false));
    let (mut world, rx) = world_with_wiring(mock, Box::new(|| 0));
    world.insert_resource(FrameTime(AT));
    let mut r = Rig {
        world,
        rx,
        _serial: serial,
    };
    let (win, child) = r.window(0, 1000, 500);
    r.point(child, 10, 5);
    char_watch(&mut r.world);
    assert_eq!(r.anim_region(win), None, "席にゴーストが居ない");

    let ghost = || SeatGhost::for_test(None, PathBuf::new());
    r.world.put_first_seat_map(ghost());
    r.point(child, 15, 5);
    char_watch(&mut r.world);
    assert_eq!(r.anim_region(win), None, "ゴーストに seriko の送り手が無い");

    let (sink, _actor) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    r.world.put_first_seat_map(ghost().with_seriko(sink));
    r.point(child, 20, 5);
    char_watch(&mut r.world);
    assert_eq!(r.anim_region(win), name("Head"));
}
