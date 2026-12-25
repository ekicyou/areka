//! 余白のある窓に届くメッセージの受け手が、余白の無い窓と同じ値を読むことのテスト。
//!
//! 出していない道具窓を実際に動かし、OS が送る知らせを本番と同じ配送表へ通す。

use std::cell::RefCell;
use std::rc::Rc;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::prelude::Entity;
use bevy_ecs::system::RunSystemOnce;

use super::dispatch_window_message;
use super::window_pos::window_pos_transition_tests::{
    DISPATCH_TARGET, SUGGESTED, create_test_window, dpichanged_message,
};
use crate::api::{get_window_long_ptr, mark_minimized, set_window_long_ptr};
use crate::bindings::{
    DestroyWindow, GWL_EXSTYLE, HWND, POINT, SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WS_EX_LAYERED,
};
use crate::ecs::App;
use crate::ecs::cursor::{CursorTrigger, answer::read_ask};
use crate::ecs::graphics::{OutputMonitor, update_output_white};
use crate::ecs::layout::{BoxSize, BoxStyle};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::types::{InsetsPx, Point, RectI, SizeI};
use crate::ecs::window::standing_monitor::fake_desktop::{self, FakeDesktop, FakeMonitor};
use crate::ecs::window::{
    DPI, DpiChangeContext, SetWindowPosCommand, Window, WindowHandle, WindowInsets, WindowPos,
    apply_window_insets, drain_window_pos_commands, insets_double, read_back_window_rect,
    standing_rect,
};
use crate::ecs::world::{EcsWorld, engage_tick_flush_guard, flush_window_pos_commands_guarded};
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
const KEEP_ORDER: u32 = (SWP_NOZORDER | SWP_NOACTIVATE) as u32;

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
        SetWindowPosCommand::enqueue(SetWindowPosCommand::new(
            WindowHandle::new(self.hwnd),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SetWindowPosFlags(flags),
            None,
        ));
        flush_window_pos_commands_guarded();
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

    fn standing(&self) -> Option<RectI> {
        standing_rect(WindowHandle::new(self.hwnd))
    }

    /// 窓の出し方を変える。重ね窓にして不透明度を決めないので、画面には何も描かれない。
    fn show(&self, command: i32) {
        let ex = get_window_long_ptr(self.hwnd, GWL_EXSTYLE).unwrap();
        set_window_long_ptr(self.hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize).unwrap();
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
