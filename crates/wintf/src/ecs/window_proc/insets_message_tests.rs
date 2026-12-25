//! 余白のある窓に届くメッセージの受け手が、余白の無い窓と同じ値を読むことのテスト。
//!
//! 出していない道具窓を実際に動かし、OS が送る知らせを本番と同じ配送表へ通す。

use std::cell::RefCell;
use std::rc::Rc;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::prelude::Entity;
use bevy_ecs::system::RunSystemOnce;

use super::window_pos::window_pos_transition_tests::{DISPATCH_TARGET, create_test_window};
use crate::api::{get_window_long_ptr, mark_minimized, set_window_long_ptr};
use crate::bindings::{
    DestroyWindow, GWL_EXSTYLE, HWND, SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WS_EX_LAYERED,
};
use crate::ecs::layout::{BoxSize, BoxStyle};
use crate::ecs::types::{InsetsPx, Point, RectI, SizeI};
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

impl Fixture {
    fn new(insets: InsetsPx) -> Self {
        let _residue = drain_window_pos_commands();
        let _residue = DpiChangeContext::take();
        // 途中で DPI の扱いが変わると OS の送る矩形が変わるので、先にそろえる。
        crate::runtime::ensure_process_dpi_awareness();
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
