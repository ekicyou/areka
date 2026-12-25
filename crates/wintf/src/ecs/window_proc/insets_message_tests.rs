//! 余白のある窓に届くメッセージの受け手が、余白の無い窓と同じ値を読むことのテスト。
//!
//! 出していない道具窓を実際に動かし、OS が送る知らせを本番と同じ配送表へ通す。

use std::cell::RefCell;
use std::rc::Rc;

use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::Entity;
use bevy_ecs::system::RunSystemOnce;

use super::dispatch_window_message;
use super::window_pos::window_pos_transition_tests::{
    DISPATCH_TARGET, SUGGESTED, create_test_window, dpichanged_message,
};
use crate::api::{get_window_long_ptr, mark_minimized, set_window_long_ptr};
use crate::bindings::{
    DestroyWindow, GWL_EXSTYLE, HTCLIENT, HTTRANSPARENT, HWND, HWND_BOTTOM, LRESULT, POINT,
    SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WINDOWPOS,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_RBUTTONDOWN,
    WM_WINDOWPOSCHANGED, WS_EX_LAYERED,
};
use crate::ecs::cursor::{CursorTrigger, answer::read_ask};
use crate::ecs::drag::{DragConfig, DragConstraint, cancel_dragging, dispatch_drag_events};
use crate::ecs::graphics::{OutputMonitor, update_output_white};
use crate::ecs::layout::{BoxSize, BoxStyle, GlobalArrangement};
use crate::ecs::pointer::nchittest_cache::clear_nchittest_cache;
use crate::ecs::pointer::{PhysicalPoint, PointerState, transfer_buffers_to_world};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::types::{InsetsPx, Point, Rect, RectI, SizeI};
use crate::ecs::window::standing_monitor::fake_desktop::{self, FakeDesktop, FakeMonitor};
use crate::ecs::window::{
    DPI, DpiChangeContext, SetWindowPosCommand, Window, WindowHandle, WindowInsets, WindowPos,
    apply_window_insets, drain_window_pos_commands, insets_double, read_back_window_rect,
    standing_rect, with_forced_batch_begin_failure,
};
use crate::ecs::world::{EcsWorld, engage_tick_flush_guard, flush_window_pos_commands_guarded};
use crate::ecs::{App, WindowMessage};
use crate::win_style::SetWindowPosFlags;

const INSETS: InsetsPx = InsetsPx {
    left: 1,
    top: 20,
    right: 300,
    bottom: 4000,
};
const START: RectI = RectI {
    left: 30,
    top: 40,
    right: 230,
    bottom: 140,
};
/// 家の画面に立つ窓の面積の半分より多くを、隣の画面へ載せる余白。
const WIDE: InsetsPx = InsetsPx {
    left: 0,
    top: 0,
    right: 500,
    bottom: 0,
};
const HOME: usize = 1;
const NEIGHBOUR: usize = 2;
const NONE: InsetsPx = InsetsPx {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
};
const KEEP_ORDER: u32 = (SWP_NOZORDER | SWP_NOACTIVATE) as u32;
/// 4 辺とも違い、[`WIDE`] と同じく窓の多くを隣の画面へ載せる余白。
const UNEVEN: InsetsPx = InsetsPx {
    left: 137,
    top: 211,
    right: 530,
    bottom: 89,
};

/// 知らせの後に読む値。
#[derive(Debug, PartialEq)]
struct Seen {
    changed: bool,
    position: Option<Point>,
    size: Option<SizeI>,
    box_size: Option<BoxSize>,
}

/// 余白を付けて [`START`] に置いた、出していない道具窓。落とすと配送を止めて壊す。
struct Fixture {
    world: Rc<RefCell<EcsWorld>>,
    entity: Entity,
    hwnd: HWND,
    insets: InsetsPx,
}

/// 200% の画面が 1 枚だけ在る並び。
fn one_monitor() -> FakeDesktop {
    let everywhere = RectI {
        left: -30_000,
        top: -30_000,
        right: 30_000,
        bottom: 30_000,
    };
    FakeDesktop {
        monitors: vec![monitor(HOME, everywhere, 192)],
        window_on: HOME,
        window_dpi: 192,
    }
}

/// 200% の家の画面の右に、150% の隣の画面が在る並び。
fn two_monitors() -> FakeDesktop {
    let bounds = |left, right| RectI {
        left,
        top: -1000,
        right,
        bottom: 1000,
    };
    FakeDesktop {
        monitors: vec![
            monitor(HOME, bounds(-1000, 300), 192),
            monitor(NEIGHBOUR, bounds(300, 2000), 144),
        ],
        window_on: HOME,
        window_dpi: 192,
    }
}

fn monitor(handle: usize, bounds: RectI, dpi: u32) -> FakeMonitor {
    FakeMonitor {
        handle,
        bounds,
        dpi: Some(dpi),
    }
}

impl Fixture {
    fn new(insets: InsetsPx) -> Self {
        Self::on(one_monitor(), insets)
    }

    fn on(desktop: FakeDesktop, insets: InsetsPx) -> Self {
        let _residue = drain_window_pos_commands();
        let _residue = DpiChangeContext::take();
        // 途中で DPI の扱いが変わると OS の送る矩形が変わるので、先にそろえる。
        crate::runtime::ensure_process_dpi_awareness();
        fake_desktop::set(Some(desktop));
        let hwnd = create_test_window();
        let world = Rc::new(RefCell::new(EcsWorld::new()));
        let entity = {
            let mut world = world.borrow_mut();
            let world = world.world_mut();
            let entity = world
                .spawn((
                    Window::default(),
                    WindowHandle::new(hwnd),
                    WindowPos::new()
                        .with_position(Point::new(START.left, START.top))
                        .with_size(SizeI::new(200, 100)),
                    BoxStyle::default(),
                ))
                .id();
            // 窓のハンドルの付け足しの手続きが実の DPI を入れるので、その後で置き直す。
            world.entity_mut(entity).insert(DPI::from_dpi(192, 192));
            entity
        };
        DISPATCH_TARGET.with(|cell| *cell.borrow_mut() = Some((world.clone(), entity)));
        let fixture = Self {
            world,
            entity,
            hwnd,
            insets,
        };
        fixture.request(insets);
        // 余白が 0 の窓には指令が積まれないので、どちらの窓も同じ指令で置く。
        fixture.write(START, KEEP_ORDER);
        fixture.seen();
        fixture
    }

    /// 余白の部品を付け、指令を積む。
    fn request(&self, insets: InsetsPx) {
        let mut world = self.world.borrow_mut();
        let world = world.world_mut();
        world.entity_mut(self.entity).insert(WindowInsets(insets));
        world.run_system_once(apply_window_insets).unwrap();
    }

    /// 自分の指令で書く。
    fn write(&self, rect: RectI, flags: u32) {
        self.enqueue(rect, flags, None);
        flush_window_pos_commands_guarded();
    }

    fn enqueue(&self, rect: RectI, flags: u32, after: Option<HWND>) {
        SetWindowPosCommand::enqueue(SetWindowPosCommand::new(
            WindowHandle::new(self.hwnd),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SetWindowPosFlags(flags),
            after.map(WindowHandle::new),
        ));
    }

    /// 配置の係と同じく、変化の印を立てずに立つ矩形を決める。
    fn place(&self, rect: RectI) {
        let mut world = self.world.borrow_mut();
        let mut pos = world
            .world_mut()
            .get_mut::<WindowPos>(self.entity)
            .expect("WindowPos");
        let pos = pos.bypass_change_detection();
        pos.position = Some(Point::new(rect.left, rect.top));
        pos.size = Some(SizeI::new(rect.right - rect.left, rect.bottom - rect.top));
    }

    /// 立つ矩形が `rect` になるように、外から動かす。
    fn move_from_outside(&self, rect: RectI) {
        let InsetsPx {
            left,
            top,
            right,
            bottom,
        } = self.insets;
        // SAFETY: Win32 境界。同じスレッドの自分の窓を動かす（受け手へ同期で届く）。
        unsafe {
            SetWindowPos(
                self.hwnd,
                std::ptr::null_mut(),
                rect.left - left,
                rect.top - top,
                rect.right - rect.left + left + right,
                rect.bottom - rect.top + top + bottom,
                KEEP_ORDER,
            )
        }
        .ok()
        .expect("SetWindowPos");
    }

    /// 最後に読んだ後の変化の印と、今の値。
    fn seen(&self) -> Seen {
        let mut world = self.world.borrow_mut();
        let world = world.world_mut();
        let entity = world.entity(self.entity);
        let pos = entity.get_ref::<WindowPos>().expect("WindowPos");
        let seen = Seen {
            changed: pos.is_changed(),
            position: pos.position,
            size: pos.size,
            box_size: entity.get::<BoxStyle>().expect("BoxStyle").size,
        };
        world.clear_trackers();
        seen
    }

    /// 余白を替え、今の立つ矩形のまま流す。
    fn widen(&mut self, insets: InsetsPx) {
        self.insets = insets;
        self.request(insets);
        flush_window_pos_commands_guarded();
    }

    /// 最後に読んだ後の DPI の変化の印と、今の値。
    fn dpi(&self) -> (bool, u16) {
        let mut world = self.world.borrow_mut();
        let world = world.world_mut();
        let dpi = world.entity(self.entity).get_ref::<DPI>().expect("DPI");
        let seen = (dpi.is_changed(), dpi.dpi_x);
        world.clear_trackers();
        seen
    }

    /// OS が窓の DPI を替えて送る知らせ。
    fn notify_dpi(&self, dpi: u16) {
        fake_desktop::change(|desktop| desktop.window_dpi = dpi.into());
        let message = dpichanged_message(self.hwnd, dpi, &SUGGESTED);
        let handled = dispatch_window_message(&self.world, self.entity, &message);
        assert_eq!(handled, Some(0));
    }

    /// 画面の矩形 `rect` で当たる子を足す。
    fn add_child(&self, rect: RectI) -> Entity {
        let bounds = Rect {
            left: rect.left as f32,
            top: rect.top as f32,
            right: rect.right as f32,
            bottom: rect.bottom as f32,
        };
        self.world
            .borrow_mut()
            .world_mut()
            .spawn((
                ChildOf(self.entity),
                GlobalArrangement {
                    transform: windows_numerics::Matrix3x2::translation(bounds.left, bounds.top),
                    bounds,
                },
            ))
            .id()
    }

    fn send(&self, msg: i32, (x, y): (i32, i32)) -> Option<LRESULT> {
        let message = WindowMessage {
            hwnd: self.hwnd,
            msg: msg as u32,
            wparam: 0,
            lparam: ((y as u16 as isize) << 16) | x as u16 as isize,
        };
        dispatch_window_message(&self.world, self.entity, &message)
    }

    /// 画面の点を OS のクライアント座標にして、マウスの知らせを送る。
    fn send_mouse(&self, msg: i32, screen: (i32, i32)) {
        let os = read_back_window_rect(self.hwnd).expect("自分の窓の矩形は読める");
        let handled = self.send(msg, (screen.0 - os.left, screen.1 - os.top));
        assert_eq!(handled, Some(0));
    }

    /// `PointerState` の持ち主と、その座標。知らせの直後と、溜めを移した後の順。
    fn pointer(&self) -> [Vec<(Entity, PhysicalPoint)>; 2] {
        let mut world = self.world.borrow_mut();
        let world = world.world_mut();
        let read = |world: &mut bevy_ecs::world::World| {
            let mut states = world.query::<(Entity, &PointerState)>();
            states
                .iter(world)
                .map(|(e, s)| (e, s.client_point))
                .collect()
        };
        let received = read(world);
        transfer_buffers_to_world(world);
        [received, read(world)]
    }

    fn standing(&self) -> Option<RectI> {
        standing_rect(WindowHandle::new(self.hwnd))
    }

    /// 重ね窓にして不透明度を決めず、出しても画面に何も描かれないようにする。
    fn make_undrawn(&self) {
        let ex = get_window_long_ptr(self.hwnd, GWL_EXSTYLE).unwrap();
        set_window_long_ptr(self.hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize).unwrap();
    }

    /// 描かれない窓の出し方を変える。
    fn show(&self, command: i32) {
        self.make_undrawn();
        // SAFETY: Win32 境界。同じスレッドの自分の窓の出し方を変えるだけ（受け手へ同期で届く）。
        let _ = unsafe { ShowWindow(self.hwnd, command) };
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        DISPATCH_TARGET.with(|cell| *cell.borrow_mut() = None);
        let _residue = drain_window_pos_commands();
        let _residue = DpiChangeContext::take();
        insets_double::clear_tables();
        fake_desktop::set(None);
        // SAFETY: Win32 境界。自プロセスが生成した窓を破棄する。
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn shifted(rect: RectI, by: i32) -> RectI {
    RectI {
        left: rect.left + by,
        top: rect.top + by,
        right: rect.right + by,
        bottom: rect.bottom + by,
    }
}

#[test]
fn a_window_with_insets_sees_the_same_moves_as_one_without() {
    let run = |insets| {
        let window = Fixture::new(insets);
        let expect_standing = |rect| {
            let expected = (insets != InsetsPx::default()).then_some(rect);
            assert_eq!(window.standing(), expected);
        };
        expect_standing(START);

        let resized = RectI {
            right: 330,
            ..shifted(START, -5)
        };
        window.move_from_outside(resized);
        expect_standing(resized);
        let outside = window.seen();

        window.move_from_outside(resized);
        let same = window.seen();

        let moved = shifted(resized, 11);
        window.write(moved, KEEP_ORDER | SWP_NOSIZE as u32);
        expect_standing(moved);
        let echo = window.seen();

        let after_dpi = shifted(moved, 13);
        DpiChangeContext::set(DpiChangeContext::new(DPI::from_dpi(192, 192), after_dpi));
        window.move_from_outside(after_dpi);
        expect_standing(after_dpi);
        [outside, same, echo, window.seen()]
    };

    let plain = run(InsetsPx::default());
    assert_eq!(
        plain.each_ref().map(|s| s.changed),
        [true, false, false, true]
    );
    assert_eq!(plain[0].position, Some(Point::new(25, 35)));
    assert_eq!(plain[0].size, Some(SizeI::new(305, 100)));
    assert_eq!(run(INSETS), plain);
}

#[test]
fn a_move_arriving_before_the_flush_is_read_with_the_old_insets() {
    let window = Fixture::new(INSETS);
    let _lock = engage_tick_flush_guard().expect("錠が既に取られている");
    window.request(InsetsPx { left: 77, ..INSETS });
    let moved = shifted(START, 9);
    window.move_from_outside(moved);
    assert_eq!(drain_window_pos_commands().len(), 1);
    assert_eq!(window.standing(), Some(moved));
    assert_eq!(
        window.seen().position,
        Some(Point::new(moved.left, moved.top))
    );
}

#[test]
fn a_move_arriving_while_the_world_is_borrowed_still_updates_the_standing_rect() {
    let window = Fixture::new(INSETS);
    let moved = shifted(START, 9);
    let borrowed = window.world.borrow_mut();
    window.move_from_outside(moved);
    drop(borrowed);
    assert_eq!(window.standing(), Some(moved));
}

#[test]
fn a_rect_arriving_while_minimized_is_read_as_it_is_and_is_not_a_standing_rect() {
    let window = Fixture::new(INSETS);
    mark_minimized(window.hwnd);
    window.move_from_outside(shifted(START, 9));
    let os = read_back_window_rect(window.hwnd).expect("自分の窓の矩形は読める");
    let seen = window.seen();
    assert_eq!(seen.position, Some(Point::new(os.left, os.top)));
    assert_eq!(
        seen.size,
        Some(SizeI::new(os.right - os.left, os.bottom - os.top))
    );
    assert_eq!(window.standing(), Some(START));
}

/// `f` の間に出た、窓の DPI の書き換えの記録の数。
fn dpi_records(f: impl FnOnce()) -> usize {
    capture_under_filter("info,wintf::transition=debug", f)
        .matches("kind=windpi ")
        .count()
}

#[test]
fn insets_over_the_neighbour_never_change_the_dpi() {
    let mut window = Fixture::on(two_monitors(), InsetsPx::default());
    window.dpi();
    let records = dpi_records(|| {
        // 広げた窓が隣の DPI になる・そのまま動く・戻す（戻す回は、位置の知らせの時点の窓の DPI が隣のまま）。
        window.widen(WIDE);
        assert_eq!(fake_desktop::window_state(), (NEIGHBOUR, 144));
        assert_eq!(window.dpi(), (false, 192));
        window.move_from_outside(shifted(START, 10));
        assert_eq!(window.dpi(), (false, 192));
        window.widen(InsetsPx { right: 5, ..WIDE });
        assert_eq!(fake_desktop::window_state(), (HOME, 192));
        assert_eq!(window.dpi(), (false, 192));
        window.widen(WIDE);
        window.widen(InsetsPx::default());
        assert_eq!(fake_desktop::window_state(), (HOME, 192));
        assert_eq!(window.dpi(), (false, 192));
    });
    assert_eq!(records, 0);
}

#[test]
fn a_standing_rect_crossing_to_the_neighbour_takes_its_dpi_without_a_notice() {
    let window = Fixture::on(two_monitors(), WIDE);
    assert_eq!(fake_desktop::window_state(), (NEIGHBOUR, 144));
    window.dpi();
    let records = dpi_records(|| window.move_from_outside(shifted(START, 200)));
    assert_eq!(window.dpi(), (true, 144));
    assert_eq!(records, 1);

    // 広げた窓の多くが家に残っていても、立つ矩形の画面の DPI になる。
    let to_the_left = InsetsPx {
        left: 500,
        right: 0,
        ..WIDE
    };
    let window = Fixture::on(two_monitors(), to_the_left);
    window.dpi();
    let records = dpi_records(|| window.move_from_outside(shifted(START, 200)));
    assert_eq!(fake_desktop::window_state(), (HOME, 192));
    assert_eq!(window.dpi(), (true, 144));
    assert_eq!(records, 1);
}

#[test]
fn an_equal_dpi_notice_leaves_no_mark_and_no_record_on_a_window_with_insets() {
    for (insets, marks) in [(INSETS, false), (InsetsPx::default(), true)] {
        let window = Fixture::new(insets);
        window.dpi();
        let records = dpi_records(|| window.notify_dpi(192));
        assert_eq!(window.dpi(), (marks, 192));
        assert_eq!(records, usize::from(marks));
    }
}

#[test]
fn a_scale_change_in_settings_ends_at_the_value_of_the_os() {
    let window = Fixture::new(INSETS);
    window.dpi();
    // 知らせの時点では、画面の DPI の読みがまだ古い値を返しうる。
    let records = dpi_records(|| window.notify_dpi(240));
    assert_eq!(window.dpi(), (true, 240));
    assert_eq!(records, 1);
    window.move_from_outside(shifted(START, 1));
    assert_eq!(window.dpi(), (false, 240));
    fake_desktop::change(|desktop| desktop.monitors[0].dpi = Some(240));
    window.move_from_outside(shifted(START, 2));
    assert_eq!(window.dpi(), (false, 240));
}

#[test]
fn a_window_with_insets_does_not_take_the_suggested_position() {
    let window = Fixture::new(INSETS);
    let before = read_back_window_rect(window.hwnd);
    window.notify_dpi(144);
    assert_eq!(window.dpi(), (true, 144));
    assert_eq!(read_back_window_rect(window.hwnd), before);
    assert_eq!(window.standing(), Some(START));
    assert!(DpiChangeContext::take().is_none());
}

#[test]
fn a_minimized_window_keeps_the_dpi_of_the_rect_it_stood_at() {
    let window = Fixture::on(two_monitors(), WIDE);
    mark_minimized(window.hwnd);
    window.dpi();
    window.move_from_outside(shifted(START, 900));
    window.notify_dpi(144);
    assert_eq!(window.dpi(), (false, 192));
}

#[test]
fn the_output_monitor_follows_the_standing_rect() {
    let mut window = Fixture::on(two_monitors(), InsetsPx::default());
    let read_output = |window: &Fixture| {
        let mut world = window.world.borrow_mut();
        let world = world.world_mut();
        let stale = world.resource_mut::<App>().take_output_tone_stale();
        world.entity_mut(window.entity).remove::<OutputMonitor>();
        world.run_system_once(update_output_white).unwrap();
        let output = world.get::<OutputMonitor>(window.entity);
        (stale, output.expect("OutputMonitor").hmonitor as usize)
    };
    read_output(&window);
    window.widen(WIDE);
    assert_eq!(read_output(&window), (false, HOME));
    window.move_from_outside(shifted(START, 200));
    assert_eq!(read_output(&window), (true, NEIGHBOUR));
}

#[test]
fn the_cursor_is_sized_by_the_dpi_of_the_standing_rect() {
    let window = Fixture::on(two_monitors(), WIDE);
    // 本物の窓の DPI と取り違えていれば外れる値にする。
    window
        .world
        .borrow_mut()
        .world_mut()
        .entity_mut(window.entity)
        .insert(DPI::from_dpi(168, 168));
    let world = window.world.borrow();
    let ask = read_ask(
        world.world(),
        window.entity,
        WindowHandle::new(window.hwnd),
        POINT { x: 40, y: 50 },
        CursorTrigger::Move,
    )
    .expect("CursorAsk");
    assert_eq!(ask.dpi, 168);
}

/// 画面の点と、立つ矩形 [`START`] の中か。余白の外の点は、余白の無い窓ではつかんでいる間にだけ届く。
const POINTS: [((i32, i32), bool); 4] = [
    ((START.left, START.top), true),
    ((START.left + 150, START.top + 99), true),
    ((START.left - 1, START.top - 20), false),
    ((START.right + 299, START.bottom + 3999), false),
];

#[test]
fn a_screen_point_reads_the_same_client_point_with_and_without_insets() {
    for insets in [InsetsPx::default(), INSETS] {
        for msg in [
            WM_MOUSEMOVE,
            WM_LBUTTONDOWN,
            WM_LBUTTONUP,
            WM_LBUTTONDBLCLK,
            WM_RBUTTONDOWN,
        ] {
            for (screen, inside) in POINTS {
                let window = Fixture::new(insets);
                let child = window.add_child(START);
                window.send_mouse(msg, screen);
                let client = PhysicalPoint::new(screen.0 - START.left, screen.1 - START.top);
                // ボタンの知らせは、当たらなければ部品を付けない。
                let expected = match (inside, msg == WM_MOUSEMOVE) {
                    (true, _) => vec![(child, client)],
                    (false, true) => vec![(window.entity, client)],
                    (false, false) => vec![],
                };
                let seen = window.pointer();
                assert_eq!(seen, [expected.clone(), expected], "{insets:?} {msg:#x}");
            }
        }
    }
}

#[test]
fn a_cursor_ask_carries_the_same_client_point_with_and_without_insets() {
    for insets in [InsetsPx::default(), INSETS] {
        let window = Fixture::new(insets);
        window.add_child(START);
        let world = window.world.borrow();
        for (screen, inside) in POINTS {
            let ask = read_ask(
                world.world(),
                window.entity,
                WindowHandle::new(window.hwnd),
                POINT {
                    x: screen.0,
                    y: screen.1,
                },
                CursorTrigger::Move,
            )
            .expect("CursorAsk");
            let client = (screen.0 - START.left, screen.1 - START.top);
            assert_eq!((ask.client, ask.see_through), (client, !inside));
        }
    }
}

#[test]
fn a_hit_question_over_the_insets_is_answered_by_the_standing_point() {
    clear_nchittest_cache();
    let answers = |insets| {
        let window = Fixture::new(insets);
        window.add_child(START);
        let outside = (START.left - 2, START.top);
        let answers = POINTS.map(|(screen, _)| window.send(WM_NCHITTEST, screen));
        (answers, window.send(WM_NCHITTEST, outside))
    };
    let (client, through) = (Some(HTCLIENT as LRESULT), Some(HTTRANSPARENT as LRESULT));
    assert_eq!(
        answers(InsetsPx::default()),
        ([client, client, None, None], None)
    );
    assert_eq!(answers(INSETS), ([client, client, through, through], None));
    clear_nchittest_cache();
}

/// `grab` をつかんで動かし、途中で余白を替えながら読んだ窓の位置。
fn drag_positions(insets: InsetsPx, later: [InsetsPx; 2], grab: (i32, i32)) -> Vec<Option<Point>> {
    cancel_dragging();
    let mut window = Fixture::new(insets);
    // 余白の上でもつかめるように、広い子を置く。
    let child = window.add_child(RectI {
        left: -9_000,
        top: -9_000,
        right: 9_000,
        bottom: 9_000,
    });
    let limit = DragConstraint {
        min_x: None,
        max_x: Some(START.left + 60),
        min_y: None,
        max_y: None,
    };
    window
        .world
        .borrow_mut()
        .world_mut()
        .entity_mut(child)
        .insert((DragConfig::default(), limit));
    let mut positions = Vec::new();
    let to = |window: &Fixture, x: i32, y: i32| {
        window.send_mouse(WM_MOUSEMOVE, (grab.0 + x, grab.1 + y));
    };
    let mut read = |window: &Fixture| {
        let seen = window.seen();
        let position = seen.position.expect("位置がある");
        let standing = RectI {
            left: position.x,
            top: position.y,
            right: position.x + 200,
            bottom: position.y + 100,
        };
        assert_eq!(seen.size, Some(SizeI::new(200, 100)));
        let InsetsPx {
            left,
            top,
            right,
            bottom,
        } = window.insets;
        let os = RectI {
            left: standing.left - left,
            top: standing.top - top,
            right: standing.right + right,
            bottom: standing.bottom + bottom,
        };
        assert_eq!(read_back_window_rect(window.hwnd), Some(os));
        if let Some(rect) = window.standing() {
            assert_eq!(rect, standing);
        }
        positions.push(seen.position);
    };

    window.send_mouse(WM_LBUTTONDOWN, grab);
    to(&window, 7, 0);
    dispatch_drag_events(window.world.borrow_mut().world_mut());
    to(&window, 10, -3);
    read(&window);
    for (step, insets) in later.into_iter().enumerate() {
        window.widen(insets);
        read(&window);
        to(&window, 20 + step as i32, 30);
        read(&window);
    }
    to(&window, 500, 40);
    read(&window);
    window.send_mouse(WM_LBUTTONUP, (grab.0 + 500, grab.1 + 40));
    dispatch_drag_events(window.world.borrow_mut().world_mut());
    read(&window);
    positions
}

#[test]
fn a_drag_moves_the_window_by_the_same_amount_whatever_the_insets_become() {
    let none = InsetsPx::default();
    let inside = (START.left + 5, START.top + 5);
    let at = |x, y| Some(Point::new(START.left + x, START.top + y));
    let expected = vec![
        at(10, -3),
        at(10, -3),
        at(20, 30),
        at(20, 30),
        at(21, 30),
        at(60, 40),
        at(60, 40),
    ];
    assert_eq!(drag_positions(none, [none; 2], inside), expected);
    let other = InsetsPx {
        left: 50,
        top: 3,
        right: 0,
        bottom: 9,
    };
    let over_the_insets = (START.left - 1, START.top - 20);
    for grab in [inside, over_the_insets] {
        assert_eq!(drag_positions(INSETS, [INSETS; 2], grab), expected);
        assert_eq!(drag_positions(INSETS, [other, none], grab), expected);
    }
    assert_eq!(drag_positions(none, [other, INSETS], inside), expected);
}

/// `f` の間に届いた位置の知らせが読んだ立つ矩形。
fn notices(f: impl FnOnce()) -> Vec<String> {
    let captured = capture_under_filter("off,wintf::ecs::window_proc=debug", f);
    let rect = |line: &str| {
        let (_, rest) = line.split_once("window_xy=")?;
        Some(rest.split_once(" client_xy=")?.0.to_owned())
    };
    captured.lines().filter_map(rect).collect()
}

/// まとめて書く道と、1 本ずつ書く道。
const FLUSHES: [fn(); 2] = [flush_window_pos_commands_guarded, || {
    with_forced_batch_begin_failure(flush_window_pos_commands_guarded)
}];

/// 余白を `from` から `to` へ替える指令を、`batch` がほかの指令と並べて積んで流す。どの知らせも、
/// 流し終わりも、立つ矩形 `rect` を読むこと。
fn every_notice_reads(
    (from, to, rect): (InsetsPx, InsetsPx, RectI),
    batch: fn(&Fixture, InsetsPx, RectI),
) {
    for (path, flush) in FLUSHES.into_iter().enumerate() {
        let window = Fixture::on(two_monitors(), from);
        window.dpi();
        window.place(rect);
        batch(&window, to, rect);
        let commands = drain_window_pos_commands();
        let count = commands.len();
        commands.into_iter().for_each(SetWindowPosCommand::enqueue);
        let seen = notices(flush);

        let case = format!("{from:?} -> {to:?} 道 {path}");
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        let expected = format!("({},{}) window_size={width}x{height}", rect.left, rect.top);
        // 1 本ずつの道では、当たっている矩形をもう一度書く指令の知らせは届かない。
        let least = if path == 0 { count } else { 1 };
        assert_eq!(seen, vec![expected; seen.len().max(least)], "{case}");
        let after = window.seen();
        assert_eq!(after.position, Some(Point::new(rect.left, rect.top)));
        assert_eq!(after.size, Some(SizeI::new(width, height)));
        let standing = (to != InsetsPx::default()).then_some(rect);
        assert_eq!(window.standing(), standing, "{case}");
        assert_eq!(window.dpi(), (false, 192), "{case}");
    }
}

/// 余白の替わり方と、流した後の立つ矩形。
fn insets_changes() -> [(InsetsPx, InsetsPx, RectI); 3] {
    [
        (NONE, UNEVEN, START),
        (UNEVEN, NONE, START),
        (WIDE, UNEVEN, shifted(START, 9)),
    ]
}

#[test]
fn an_order_only_command_after_new_insets_reads_the_new_rect() {
    for change in insets_changes() {
        every_notice_reads(change, |window, to, _| {
            window.request(to);
            let keep_rect = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32;
            window.enqueue(RectI::default(), keep_rect, Some(HWND_BOTTOM));
        });
    }
}

#[test]
fn a_move_before_a_marked_rect_and_new_insets_reads_the_new_rect() {
    for change in insets_changes() {
        every_notice_reads(change, |window, to, rect| {
            window.enqueue(rect, KEEP_ORDER | SWP_NOSIZE as u32, None);
            window.enqueue(rect, SWP_NOACTIVATE as u32, Some(HWND_BOTTOM));
            window.request(to);
        });
    }
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_showing_or_hiding_with_new_insets_reads_the_new_rect() {
    const KEEP_RECT: u32 = KEEP_ORDER | (SWP_NOMOVE | SWP_NOSIZE) as u32;
    for change in insets_changes() {
        every_notice_reads(change, |window, to, _| {
            window.make_undrawn();
            window.request(to);
            window.enqueue(RectI::default(), KEEP_RECT | SWP_SHOWWINDOW as u32, None);
        });
        every_notice_reads(change, |window, to, rect| {
            window.show(SW_SHOWNA);
            window.place(rect);
            window.request(to);
            window.enqueue(RectI::default(), KEEP_RECT | SWP_HIDEWINDOW as u32, None);
        });
    }
}

/// 余白の無い窓でも、束の中の順だけの指令の知らせが、同じ束の移動の前の位置へ戻さないこと。
#[test]
fn an_order_only_command_beside_a_move_keeps_the_new_position_without_insets() {
    let order_only = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32;
    let move_only = KEEP_ORDER | SWP_NOSIZE as u32;
    let moved = shifted(START, 50);
    for order_first in [false, true] {
        let window = Fixture::new(NONE);
        window.place(moved);
        if order_first {
            window.enqueue(RectI::default(), order_only, Some(HWND_BOTTOM));
        }
        window.enqueue(moved, move_only, None);
        if !order_first {
            window.enqueue(RectI::default(), order_only, Some(HWND_BOTTOM));
        }
        flush_window_pos_commands_guarded();
        let position = window.seen().position;
        assert_eq!(position, Some(Point::new(moved.left, moved.top)));
    }
}

/// 外から届いた、中身が窓の今の矩形と違う知らせ。余白の無い窓は、OS へ尋ねずに知らせの値をそのまま読む。
#[test]
fn only_a_window_with_insets_reads_the_os_rect_instead_of_the_notice() {
    let stale = shifted(START, 50);
    for (insets, read) in [(NONE, stale), (INSETS, START)] {
        let window = Fixture::new(insets);
        let notice = WINDOWPOS {
            hwnd: window.hwnd,
            x: stale.left,
            y: stale.top,
            cx: stale.right - stale.left,
            cy: stale.bottom - stale.top,
            ..Default::default()
        };
        let message = WindowMessage {
            hwnd: window.hwnd,
            msg: WM_WINDOWPOSCHANGED as u32,
            wparam: 0,
            lparam: &notice as *const WINDOWPOS as isize,
        };
        dispatch_window_message(&window.world, window.entity, &message);
        let position = window.seen().position;
        assert_eq!(position, Some(Point::new(read.left, read.top)));
    }
}

/// 本物の最小化で届く知らせの時点で、OS がもう最小化と答えることも確かめる。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_the_tiny_rect_of_a_minimized_window_is_not_a_standing_rect() {
    for insets in [InsetsPx::default(), INSETS] {
        let window = Fixture::new(insets);
        let standing = window.standing();
        // 隠れた窓からじかに最小化すると、知らせが届かないことがある。
        window.show(SW_SHOWNA);
        window.seen();
        window.show(SW_SHOWMINNOACTIVE);
        let os = read_back_window_rect(window.hwnd).expect("自分の窓の矩形は読める");
        let minimized = window.seen();
        assert!(minimized.changed, "最小化の知らせが届いていない");
        assert_eq!(minimized.position, Some(Point::new(os.left, os.top)));
        assert_eq!(
            minimized.size,
            Some(SizeI::new(os.right - os.left, os.bottom - os.top))
        );
        assert_eq!(window.standing(), standing);

        window.show(SW_SHOWNOACTIVATE);
        let restored = window.seen();
        assert_eq!(restored.position, Some(Point::new(START.left, START.top)));
        assert_eq!(restored.size, Some(SizeI::new(200, 100)));
        assert_eq!(window.standing(), standing);
    }
}
