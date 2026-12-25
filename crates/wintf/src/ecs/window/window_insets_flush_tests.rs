//! 余白の指令が積まれて流れるまでのテスト。成功は自分の見えない窓、失敗は在り得ない取っ手で起こす。
//!
//! 途中でプロセスの DPI の扱いが変わると OS の答える矩形が変わるので、実の窓を使うテストは先にそろえる。
//! 立つ矩形の表はプロセスで 1 つなので、偽の取っ手はテストごとに別の値にする。

use super::insets_double::{FlushedRects, clear_tables, flush_without_os};
use super::*;
use crate::api::{get_window_long_ptr, mark_minimized, set_window_owner, with_test_window};
use crate::bindings::{
    GW_HWNDNEXT, GWLP_HWNDPARENT, GetWindow, IsWindow, SWP_SHOWWINDOW, WS_POPUP,
};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::types::SizeI;
use crate::ecs::window::{
    WindowHidden, drain_window_pos_commands, flush_window_pos_commands,
    with_forced_batch_begin_failure,
};
use crate::ecs::world::{EcsWorld, UISetup};
use alloc_count_kit::AllocSession;
use bevy_ecs::schedule::{Schedule, SingleThreadedExecutor};

const INSETS: InsetsPx = InsetsPx {
    left: 1,
    top: 20,
    right: 30,
    bottom: 40,
};
const STANDING: RectI = RectI {
    left: 100,
    top: 200,
    right: 160,
    bottom: 280,
};
const EXPANDED: RectI = RectI {
    left: 99,
    top: 180,
    right: 190,
    bottom: 320,
};
const KEEP_ORDER: i32 = SWP_NOZORDER | SWP_NOACTIVATE;

fn fake(tag: usize) -> WindowHandle {
    let window = WindowHandle::from_raw((0xFFFF_FD00 | tag) as *mut _);
    // SAFETY: Win32 境界。取っ手の値を調べるだけで、無効な値には偽が返る。
    assert!(!unsafe { IsWindow(window.hwnd()) }.as_bool());
    window
}

fn command(window: WindowHandle, rect: RectI, flags: i32) -> SetWindowPosCommand {
    SetWindowPosCommand::new(
        window,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        SetWindowPosFlags(flags as u32),
        None,
    )
}

fn window_pos(rect: RectI) -> WindowPos {
    WindowPos::new()
        .with_position(Point::new(rect.left, rect.top))
        .with_size(SizeI::new(rect.right - rect.left, rect.bottom - rect.top))
}

/// 位置の反映まで済ませた、余白の部品の無い窓を 1 枚持つ世界。
fn world_with(window: WindowHandle, pos: WindowPos) -> (EcsWorld, Entity) {
    let mut ecs = EcsWorld::new();
    let entity = ecs.world_mut().spawn((Window::default(), pos, window)).id();
    run(&mut ecs);
    (ecs, entity)
}

/// 窓の段を 1 回回し、積まれた指令を取り出す。
fn run(ecs: &mut EcsWorld) -> Vec<SetWindowPosCommand> {
    ecs.world_mut().run_schedule(UISetup);
    drain_window_pos_commands()
}

/// 窓の段を 1 回回し、積まれた指令を OS へ流して、その本数を返す。
fn run_and_flush(ecs: &mut EcsWorld) -> usize {
    let commands = run(ecs);
    let count = commands.len();
    commands.into_iter().for_each(SetWindowPosCommand::enqueue);
    flush_window_pos_commands();
    count
}

fn set_insets(ecs: &mut EcsWorld, entity: Entity, insets: InsetsPx) {
    ecs.world_mut()
        .entity_mut(entity)
        .insert(WindowInsets(insets));
}

fn os_rect(window: WindowHandle) -> RectI {
    read_back_window_rect(window.hwnd()).expect("自分の窓の矩形は読める")
}

#[test]
fn a_move_and_new_insets_in_one_frame_make_one_command() {
    let window = fake(0x01);
    let (mut ecs, entity) = world_with(window, window_pos(RectI::default()));
    let moved = command(window, STANDING, KEEP_ORDER | SWP_NOSIZE);
    SetWindowPosCommand::enqueue(moved);
    ecs.world_mut()
        .get_mut::<WindowPos>(entity)
        .unwrap()
        .bypass_change_detection()
        .clone_from(&window_pos(STANDING));
    set_insets(&mut ecs, entity, INSETS);

    let commands = run(&mut ecs);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].flags.0, KEEP_ORDER as u32);
    assert_eq!(
        flush_without_os(&commands),
        [FlushedRects {
            standing: STANDING,
            expanded: EXPANDED,
        }]
    );
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn the_same_insets_enqueue_nothing_even_when_marked_changed() {
    let window = fake(0x03);
    let (mut ecs, entity) = world_with(window, window_pos(STANDING));
    set_insets(&mut ecs, entity, INSETS);
    let commands = run(&mut ecs);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].tag.origin, ORIGIN_WINDOW_INSETS);
    flush_without_os(&commands);

    assert!(run(&mut ecs).is_empty());
    set_insets(&mut ecs, entity, INSETS);
    assert!(run(&mut ecs).is_empty());
}

#[test]
fn insets_that_were_always_zero_enqueue_nothing_and_leave_no_row() {
    let window = fake(0x05);
    let (mut ecs, entity) = world_with(window, window_pos(STANDING));
    set_insets(&mut ecs, entity, InsetsPx::default());
    assert!(run(&mut ecs).is_empty());
    assert!(ROWS.with_borrow(|rows| rows.is_empty()));
}

#[test]
fn insets_back_to_zero_restore_the_size_and_empty_the_tables() {
    let window = fake(0x07);
    let (mut ecs, entity) = world_with(window, window_pos(STANDING));
    set_insets(&mut ecs, entity, INSETS);
    flush_without_os(&run(&mut ecs));
    set_insets(&mut ecs, entity, InsetsPx::default());
    let flushed = flush_without_os(&run(&mut ecs));
    assert_eq!(
        flushed,
        [FlushedRects {
            standing: STANDING,
            expanded: STANDING,
        }]
    );
    assert_eq!(standing_rect(window), None);
    assert!(ROWS.with_borrow(|rows| rows.is_empty()));
}

#[test]
fn a_failed_write_is_enqueued_again_once_until_the_insets_change() {
    let window = fake(0x09);
    let (mut ecs, entity) = world_with(window, window_pos(STANDING));
    set_insets(&mut ecs, entity, INSETS);
    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
    assert_eq!(standing_rect(window), None);

    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(run_and_flush(&mut ecs), 0);
    assert_eq!(run_and_flush(&mut ecs), 0);

    set_insets(&mut ecs, entity, InsetsPx { left: 7, ..INSETS });
    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(run_and_flush(&mut ecs), 0);
}

#[test]
fn an_undecided_position_waits_without_using_up_the_retry() {
    let window = fake(0x0b);
    let (mut ecs, entity) = world_with(window, WindowPos::default());
    set_insets(&mut ecs, entity, INSETS);
    assert!(run(&mut ecs).is_empty());
    assert!(run(&mut ecs).is_empty());

    ecs.world_mut()
        .get_mut::<WindowPos>(entity)
        .unwrap()
        .bypass_change_detection()
        .clone_from(&window_pos(STANDING));
    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(run_and_flush(&mut ecs), 1);
    assert_eq!(run_and_flush(&mut ecs), 0);
}

#[test]
fn a_minimized_window_waits_without_using_up_the_retry() {
    with_test_window(0, WS_POPUP, None, |hwnd| {
        let window = WindowHandle::new(hwnd);
        let (mut ecs, entity) = world_with(window, window_pos(STANDING));
        set_insets(&mut ecs, entity, INSETS);
        // 取り出した指令を流さないので、余白は書けていないままである。
        assert_eq!(run(&mut ecs).len(), 1);

        mark_minimized(hwnd);
        assert!(run(&mut ecs).is_empty());
        set_insets(&mut ecs, entity, InsetsPx { left: 7, ..INSETS });
        assert!(run(&mut ecs).is_empty());
        assert_eq!(target(hwnd), INSETS);
        assert!(take_retry(hwnd));
        clear_tables();
    });
}

/// 余白を書けていない窓が最小化され、小さい矩形の指令がほかの係から積まれた場面。
#[test]
fn a_command_for_a_minimized_window_does_not_settle_its_insets() {
    with_test_window(0, WS_POPUP, None, |hwnd| {
        let window = WindowHandle::new(hwnd);
        set_target(hwnd, INSETS);
        mark_minimized(hwnd);
        settle(&[command(window, STANDING, KEEP_ORDER)]);
        finish();
        assert_eq!(standing_rect(window), None);
        assert_eq!(contract(hwnd, EXPANDED), EXPANDED);
        assert!(take_retry(hwnd));
        clear_tables();
    });
}

#[test]
fn removing_the_handle_forgets_the_window_and_a_new_one_is_sent_again() {
    let (first, second) = (fake(0x0d), fake(0x0f));
    let (mut ecs, entity) = world_with(first, window_pos(STANDING));
    set_insets(&mut ecs, entity, INSETS);
    flush_without_os(&run(&mut ecs));
    assert_eq!(standing_rect(first), Some(STANDING));

    let mut window = ecs.world_mut().entity_mut(entity);
    window.remove::<WindowHandle>();
    assert_eq!(standing_rect(first), None);
    assert!(ROWS.with_borrow(|rows| rows.is_empty()));

    window.insert(second);
    let commands = run(&mut ecs);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].hwnd.hwnd(), second.hwnd());
}

#[test]
fn a_window_is_widened_before_it_is_shown() {
    let window = fake(0x11);
    let (mut ecs, entity) = world_with(window, window_pos(STANDING));
    ecs.world_mut().entity_mut(entity).insert(WindowHidden);
    run(&mut ecs);
    ecs.world_mut().entity_mut(entity).remove::<WindowHidden>();
    set_insets(&mut ecs, entity, INSETS);
    let commands = run(&mut ecs);
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0].tag.origin, ORIGIN_WINDOW_INSETS);
    assert_ne!(commands[1].flags.0 & SWP_SHOWWINDOW as u32, 0);
}

/// 余白のある窓と無い窓を同じ流しで書き、OS の矩形と表を確かめる。
fn both_windows_land(flush: fn()) {
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(0, WS_POPUP, None, |with_insets| {
        with_test_window(0, WS_POPUP, None, |plain| {
            let (with_insets, plain) = (WindowHandle::new(with_insets), WindowHandle::new(plain));
            set_target(with_insets.hwnd(), INSETS);
            SetWindowPosCommand::enqueue(command(with_insets, STANDING, KEEP_ORDER));
            SetWindowPosCommand::enqueue(command(plain, STANDING, KEEP_ORDER));
            flush();
            assert_eq!(os_rect(with_insets), EXPANDED);
            assert_eq!(os_rect(plain), STANDING);
            assert_eq!(standing_rect(with_insets), Some(STANDING));
            assert_eq!(standing_rect(plain), None);
            assert_eq!(contract(with_insets.hwnd(), EXPANDED), STANDING);
            clear_tables();
        });
    });
}

#[test]
fn a_batch_writes_the_expanded_rect_only_to_the_window_with_insets() {
    both_windows_land(flush_window_pos_commands);
}

#[test]
fn one_by_one_writes_land_on_the_same_rects_as_the_batch() {
    both_windows_land(|| with_forced_batch_begin_failure(flush_window_pos_commands));
}

#[test]
fn a_batch_broken_by_a_dead_window_undoes_only_that_window() {
    crate::runtime::ensure_process_dpi_awareness();
    let dead = fake(0x13);
    with_test_window(0, WS_POPUP, None, |alive| {
        let alive = WindowHandle::new(alive);
        for window in [alive, dead] {
            set_target(window.hwnd(), INSETS);
            SetWindowPosCommand::enqueue(command(window, STANDING, KEEP_ORDER));
        }
        flush_window_pos_commands();
        assert_eq!(os_rect(alive), EXPANDED);
        assert_eq!(standing_rect(alive), Some(STANDING));
        assert_eq!(contract(alive.hwnd(), EXPANDED), STANDING);
        assert_eq!(standing_rect(dead), None);
        assert_eq!(contract(dead.hwnd(), EXPANDED), EXPANDED);
        clear_tables();
    });
}

/// まとめての書き込みが窓を動かした後に失敗し、書き直しも失敗した場面。
#[test]
fn a_failed_rewrite_keeps_the_insets_of_a_window_the_batch_already_moved() {
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(0, WS_POPUP, None, |moved| {
        with_test_window(0, WS_POPUP, None, |unmoved| {
            let (moved, unmoved) = (WindowHandle::new(moved), WindowHandle::new(unmoved));
            for window in [moved, unmoved] {
                set_target(window.hwnd(), INSETS);
            }
            let commands = [
                command(moved, STANDING, KEEP_ORDER),
                command(unmoved, STANDING, KEEP_ORDER),
            ];
            settle(&commands);
            let args = window_pos_args(&commands[0]);
            // SAFETY: Win32 境界。渡すのはこのテストが持つ窓の取っ手と整数だけ。
            unsafe {
                crate::ecs::window::guarded_set_window_pos(
                    moved, None, args.x, args.y, args.cx, args.cy, args.flags,
                )
            }
            .unwrap();
            for cmd in &commands {
                note_write(cmd, false);
            }
            finish();
            assert_eq!(contract(moved.hwnd(), EXPANDED), STANDING);
            assert_eq!(standing_rect(moved), Some(STANDING));
            assert_eq!(contract(unmoved.hwnd(), EXPANDED), EXPANDED);
            assert_eq!(standing_rect(unmoved), None);
            clear_tables();
        });
    });
}

#[test]
fn records_keep_the_standing_rect_and_only_the_os_line_is_expanded() {
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(0, WS_POPUP, None, |hwnd| {
        let window = WindowHandle::new(hwnd);
        set_target(hwnd, INSETS);
        let captured = capture_under_filter(
            "off,wintf::transition=debug,wintf::ecs::window=debug",
            || {
                SetWindowPosCommand::enqueue(command(window, STANDING, KEEP_ORDER));
                flush_window_pos_commands();
            },
        );
        let line = |needle: &str| {
            let mut lines = captured.lines().filter(|line| line.contains(needle));
            let found = lines.next().expect(needle).to_owned();
            assert_eq!(lines.next(), None, "{needle} の行は 1 本");
            found
        };
        let write = line("kind=write ");
        assert!(write.contains("x=100 y=200 cx=60 cy=80"), "{write}");
        assert!(write.contains("ax=100 ay=200 aw=60 ah=80"), "{write}");
        let os_line = line("Calling SetWindowPos");
        assert!(os_line.contains("x=99 y=180 cx=91 cy=140"), "{os_line}");
        clear_tables();
    });
}

#[test]
fn the_double_keeps_the_side_a_command_does_not_write() {
    let (with_insets, plain) = (fake(0x15), fake(0x17));
    set_target(with_insets.hwnd(), INSETS);
    let moved = RectI {
        left: 0,
        top: 0,
        right: 60,
        bottom: 80,
    };
    let flushed = flush_without_os(&[
        command(with_insets, STANDING, KEEP_ORDER),
        command(plain, STANDING, KEEP_ORDER),
        command(with_insets, RectI::default(), KEEP_ORDER | SWP_NOSIZE),
        command(plain, RectI::default(), KEEP_ORDER | SWP_NOSIZE),
    ]);
    assert_eq!(flushed[2].standing, moved);
    assert_eq!(
        flushed[3],
        FlushedRects {
            standing: moved,
            expanded: moved,
        }
    );
    assert_eq!(standing_rect(with_insets), Some(moved));

    clear_tables();
    assert_eq!(standing_rect(with_insets), None);
    assert_eq!(contract(with_insets.hwnd(), EXPANDED), EXPANDED);
}

/// 余白を持たない窓・0 の部品を持つ窓・0 へ戻し終えた窓の毎フレームは、確保しない。
#[test]
fn a_frame_without_insets_does_not_allocate() {
    let session = AllocSession::begin();
    let mut world = World::new();
    let [_, zero, back] = [0x19, 0x1b, 0x1d].map(|tag| {
        world
            .spawn((Window::default(), window_pos(STANDING), fake(tag)))
            .id()
    });
    let none = WindowInsets(InsetsPx::default());
    world.entity_mut(zero).insert(none);
    world.entity_mut(back).insert(WindowInsets(INSETS));
    let mut frame = Schedule::default();
    frame.set_executor(SingleThreadedExecutor::new());
    frame.add_systems(apply_window_insets);
    frame.run(&mut world);
    flush_without_os(&drain_window_pos_commands());
    world.entity_mut(back).insert(none);
    frame.run(&mut world);
    flush_without_os(&drain_window_pos_commands());
    frame.run(&mut world);
    assert!(ROWS.with_borrow(|rows| rows.is_empty()));

    let window = fake(0x1d);
    let mut lap = |extra: bool| {
        let (_, tally) = session.window(|| {
            frame.run(&mut world);
            std::hint::black_box((
                to_standing_point(window.hwnd(), (1, 2)),
                contract(window.hwnd(), STANDING),
                standing_rect(window),
            ));
            if extra {
                drop(std::hint::black_box(Box::new(0u64)));
            }
        });
        (tally.allocs, tally.reallocs)
    };
    assert_eq!(lap(false), (0, 0));
    assert_eq!(lap(true), (1, 0), "較正");
    assert!(drain_window_pos_commands().is_empty());
}

/// 重なりの順で `upper` が `lower` より手前に在る。
fn is_above(upper: WindowHandle, lower: WindowHandle) -> bool {
    let mut at = upper.hwnd();
    while !at.is_null() {
        // SAFETY: Win32 境界。読み取りのみ。
        at = unsafe { GetWindow(at, GW_HWNDNEXT as u32) };
        if at == lower.hwnd() {
            return true;
        }
    }
    false
}

/// キャラクター・その持つバルーン・ほかのキャラクターの重なりの順と持ち主は、余白が無いときも、
/// 在るときも、替わった後も、同じ順の指令で同じになる。
#[test]
fn order_commands_and_owner_links_are_the_same_with_every_insets() {
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(0, WS_POPUP, None, |character| {
        with_test_window(0, WS_POPUP, None, |balloon| {
            with_test_window(0, WS_POPUP, None, |other| {
                set_window_owner(balloon, character).expect("持ち主を張る");
                let all = [character, balloon, other].map(WindowHandle::new);
                let [character, balloon, other] = all;
                let mut ecs = EcsWorld::new();
                let entity = ecs
                    .world_mut()
                    .spawn((Window::default(), window_pos(STANDING), character))
                    .id();
                run_and_flush(&mut ecs);
                let shape = || {
                    let owner = get_window_long_ptr(balloon.hwnd(), GWLP_HWNDPARENT);
                    assert_eq!(owner.expect("持ち主を読む"), character.hwnd() as isize);
                    all.map(|a| all.map(|b| a.hwnd() != b.hwnd() && is_above(a, b)))
                };
                let order = |window: WindowHandle, after: WindowHandle| {
                    SetWindowPosCommand::enqueue(SetWindowPosCommand::new(
                        window,
                        0,
                        0,
                        0,
                        0,
                        SetWindowPosFlags((SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32),
                        Some(after),
                    ));
                };
                let mut plain = None;
                for insets in [
                    None,
                    Some(InsetsPx::default()),
                    Some(INSETS),
                    Some(InsetsPx { left: 7, ..INSETS }),
                    Some(InsetsPx::default()),
                ] {
                    // ほかのキャラクターをキャラクターの組の後ろへ、次に組をその後ろへ。
                    order(other, character);
                    if let Some(insets) = insets {
                        set_insets(&mut ecs, entity, insets);
                    }
                    run_and_flush(&mut ecs);
                    let first = shape();
                    order(character, other);
                    run_and_flush(&mut ecs);
                    let seen = [first, shape()];
                    let by = insets.unwrap_or_default();
                    assert_eq!(
                        os_rect(character).left,
                        STANDING.left - by.left,
                        "{insets:?}"
                    );
                    assert_ne!(seen[0], seen[1], "較正: 順の指令で順が変わる");
                    assert_eq!(seen, *plain.get_or_insert(seen), "{insets:?}");
                }
                clear_tables();
            });
        });
    });
}
