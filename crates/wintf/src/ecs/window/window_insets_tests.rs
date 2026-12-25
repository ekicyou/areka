//! 窓の余白の足し引きと、求める余白・書いた余白・立つ矩形の表のテスト。
//!
//! 立つ矩形の表はプロセスで 1 つなので、窓の取っ手はテストごとに別の値にする。

use super::*;
use crate::win_style::SetWindowPosFlags;

const INSETS: InsetsPx = InsetsPx {
    left: 1,
    top: 20,
    right: 300,
    bottom: 4000,
};

const STANDING: RectI = RectI {
    left: -50,
    top: 60,
    right: 150,
    bottom: 360,
};

const EXPANDED: RectI = RectI {
    left: -51,
    top: 40,
    right: 450,
    bottom: 4360,
};

fn window(raw: usize) -> WindowHandle {
    WindowHandle::from_raw(raw as *mut _)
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

/// 広げる前の引数。
fn standing_args(window: WindowHandle, flags: i32) -> WindowPosArgs {
    WindowPosArgs {
        hwnd: window.hwnd(),
        hwnd_insert_after: None,
        x: STANDING.left,
        y: STANDING.top,
        cx: STANDING.right - STANDING.left,
        cy: STANDING.bottom - STANDING.top,
        flags: SetWindowPosFlags(flags as u32),
    }
}

fn args_rect(args: WindowPosArgs) -> RectI {
    RectI {
        left: args.x,
        top: args.y,
        right: args.x + args.cx,
        bottom: args.y + args.cy,
    }
}

/// 余白を求め、位置と大きさの指令を 1 本流し終えた窓にする。
fn applied_window(raw: usize) -> WindowHandle {
    let window = window(raw);
    set_target(window.hwnd(), INSETS);
    settle(&[command(window, STANDING, 0)]);
    finish();
    window
}

fn row_of(window: WindowHandle) -> Option<Row> {
    ROWS.with_borrow(|rows| rows.get(&window.hwnd()).copied())
}

#[test]
fn four_different_insets_round_trip_between_standing_and_os_rects() {
    let window = applied_window(0x5a01);
    let expanded = expand(standing_args(window, 0));
    assert_eq!(args_rect(expanded), EXPANDED);
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn expand_leaves_the_sides_the_command_does_not_write() {
    let window = applied_window(0x5a02);
    let original = standing_args(window, SWP_NOMOVE);
    let expanded = expand(original);
    assert_eq!((expanded.x, expanded.y), (original.x, original.y));
    assert_eq!((expanded.cx, expanded.cy), (501, 4320));

    let original = standing_args(window, SWP_NOSIZE);
    let expanded = expand(original);
    assert_eq!((expanded.x, expanded.y), (-51, 40));
    assert_eq!((expanded.cx, expanded.cy), (original.cx, original.cy));

    let original = standing_args(window, SWP_NOMOVE | SWP_NOSIZE);
    assert_eq!(expand(original), original);
}

#[test]
fn points_shift_by_the_left_and_top_insets_only() {
    let window = applied_window(0x5a03);
    assert_eq!(to_standing_point(window.hwnd(), (0, 25)), (-1, 5));
    assert_eq!(
        standing_to_client(window, Point::new(-1, 5)),
        Point::new(0, 25)
    );
    assert_eq!(to_os_origin(window.hwnd(), (-50, 60)), (-51, 40));
}

#[test]
fn a_window_without_insets_is_untouched() {
    let _other = applied_window(0x5a04);
    let window = window(0x5a05);
    set_target(window.hwnd(), InsetsPx::default());
    settle(&[command(window, STANDING, 0)]);
    note_standing(window.hwnd(), STANDING);
    write_failed(window.hwnd());

    let original = standing_args(window, 0);
    assert_eq!(expand(original), original);
    assert_eq!(contract(window.hwnd(), STANDING), STANDING);
    assert_eq!(to_standing_point(window.hwnd(), (3, 4)), (3, 4));
    assert_eq!(
        standing_to_client(window, Point::new(3, 4)),
        Point::new(3, 4)
    );
    assert_eq!(to_os_origin(window.hwnd(), (3, 4)), (3, 4));
    assert_eq!(standing_rect(window), None);
    assert_eq!(row_of(window), None);
}

#[test]
fn a_rect_arriving_before_the_flush_is_contracted_by_the_old_insets() {
    let window = applied_window(0x5a06);
    set_target(window.hwnd(), InsetsPx { left: 7, ..INSETS });
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);

    settle(&[command(window, STANDING, 0)]);
    let expanded = args_rect(expand(standing_args(window, 0)));
    assert_eq!(expanded.left, STANDING.left - 7);
    assert_eq!(contract(window.hwnd(), expanded), STANDING);
}

#[test]
fn settle_waits_for_a_command_that_writes_both_position_and_size() {
    let window = window(0x5a07);
    set_target(window.hwnd(), INSETS);
    for flags in [SWP_NOMOVE, SWP_NOSIZE, SWP_NOMOVE | SWP_NOSIZE] {
        settle(&[command(window, STANDING, flags)]);
        assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
        assert_eq!(standing_rect(window), None);
    }
    settle(&[
        command(window, RectI::default(), SWP_NOMOVE | SWP_NOSIZE),
        command(window, STANDING, 0),
    ]);
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn settle_passes_over_windows_without_pending_insets() {
    let settled = applied_window(0x5a11);
    let (row_less, pending) = (window(0x5a12), window(0x5a13));
    set_target(pending.hwnd(), INSETS);
    settle(&[
        command(row_less, STANDING, 0),
        command(settled, RectI::default(), 0),
        command(pending, STANDING, 0),
    ]);
    assert_eq!(row_of(row_less), None);
    assert_eq!(row_of(settled).unwrap().previous, None);
    assert_eq!(standing_rect(settled), Some(STANDING));
    assert_eq!(contract(pending.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(pending), Some(STANDING));
}

/// 重なりの指令を挟んで位置と大きさの指令が 2 本残った窓。
fn two_whole_commands(window: WindowHandle) -> (SetWindowPosCommand, SetWindowPosCommand) {
    set_target(window.hwnd(), INSETS);
    let first = command(window, STANDING, 0);
    let last = command(window, SECOND, 0);
    settle(&[
        first.clone(),
        command(window, RectI::default(), SWP_NOMOVE | SWP_NOSIZE),
        last.clone(),
    ]);
    (first, last)
}

const SECOND: RectI = RectI {
    left: 5,
    top: 6,
    right: 105,
    bottom: 206,
};

#[test]
fn the_last_whole_command_decides_the_standing_rect() {
    let window = window(0x5a14);
    let (first, last) = two_whole_commands(window);
    assert_eq!(standing_rect(window), Some(SECOND));
    note_write(&first, true);
    note_write(&last, true);
    finish();
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(SECOND));
}

#[test]
fn a_failure_after_a_successful_whole_write_keeps_the_written_insets_and_rect() {
    let window = window(0x5a15);
    let (first, last) = two_whole_commands(window);
    note_write(&first, true);
    note_write(&last, false);
    finish();
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn after_a_failed_write_the_next_whole_command_writes_the_new_insets_again() {
    let window = applied_window(0x5a17);
    set_target(window.hwnd(), InsetsPx { left: 7, ..INSETS });
    let (first, last) = (command(window, STANDING, 0), command(window, SECOND, 0));
    settle(std::slice::from_ref(&first));
    note_write(&first, false);
    assert_eq!(standing_rect(window), Some(STANDING));
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);

    settle(std::slice::from_ref(&last));
    assert_eq!(window_pos_args(&last).x, SECOND.left - 7);
    note_write(&last, true);
    finish();
    assert_eq!(standing_rect(window), Some(SECOND));
    assert!(!take_retry(window.hwnd()));
}

#[test]
fn a_notice_of_a_window_whose_rect_cannot_be_read_is_taken_as_it_is_sent() {
    let window = applied_window(0xFFFF_FC01);
    assert_eq!(read_back_window_rect(window.hwnd()), None);
    let args = window_pos_args(&command(window, SECOND, 0));
    receive(
        window.hwnd(),
        &WINDOWPOS {
            x: args.x,
            y: args.y,
            cx: args.cx,
            cy: args.cy,
            ..Default::default()
        },
    );
    assert_eq!(standing_rect(window), Some(SECOND));
    forget(window.hwnd());
}

#[test]
fn only_a_failed_write_of_position_and_size_undoes_the_insets() {
    let window = window(0x5a16);
    set_target(window.hwnd(), INSETS);
    let whole = command(window, STANDING, 0);
    settle(std::slice::from_ref(&whole));
    for flags in [SWP_NOMOVE, SWP_NOSIZE, SWP_NOMOVE | SWP_NOSIZE] {
        note_write(&command(window, STANDING, flags), false);
        assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    }
    note_write(&whole, false);
    assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
    assert_eq!(standing_rect(window), None);
}

#[test]
fn the_first_failed_write_returns_to_no_insets_and_no_standing_rect() {
    let window = window(0x5a08);
    set_target(window.hwnd(), INSETS);
    settle(&[command(window, STANDING, 0)]);
    write_failed(window.hwnd());
    finish();
    assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
    assert_eq!(standing_rect(window), None);
}

#[test]
fn a_failed_write_restores_the_previous_insets_and_standing_rect() {
    let window = applied_window(0x5a09);
    set_target(window.hwnd(), InsetsPx::default());
    settle(&[command(window, RectI::default(), 0)]);
    assert_eq!(standing_rect(window), Some(RectI::default()));
    write_failed(window.hwnd());
    finish();
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn a_failure_after_the_insets_were_written_does_not_roll_them_back() {
    let window = applied_window(0x5a0a);
    settle(&[command(window, STANDING, 0)]);
    write_failed(window.hwnd());
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);
    assert_eq!(standing_rect(window), Some(STANDING));
}

#[test]
fn unwritten_insets_are_retried_once_until_the_target_is_set_again() {
    let window = window(0x5a0b);
    assert!(!take_retry(window.hwnd()));
    set_target(window.hwnd(), INSETS);
    assert!(take_retry(window.hwnd()));
    assert!(!take_retry(window.hwnd()));

    set_target(window.hwnd(), INSETS);
    assert!(take_retry(window.hwnd()));

    settle(&[command(window, STANDING, 0)]);
    finish();
    set_target(window.hwnd(), INSETS);
    assert!(!take_retry(window.hwnd()));
}

#[test]
fn a_window_back_to_zero_leaves_both_tables_only_after_the_write() {
    let window = applied_window(0x5a0c);
    set_target(window.hwnd(), InsetsPx::default());
    finish();
    assert_eq!(standing_rect(window), Some(STANDING));
    assert_eq!(contract(window.hwnd(), EXPANDED), STANDING);

    settle(&[command(window, STANDING, 0)]);
    assert_eq!(standing_rect(window), Some(STANDING));
    finish();
    assert_eq!(standing_rect(window), None);
    assert_eq!(row_of(window), None);
}

#[test]
fn a_forgotten_window_is_not_revived_by_a_late_notice() {
    let window = applied_window(0x5a0d);
    forget(window.hwnd());
    note_standing(window.hwnd(), STANDING);
    assert_eq!(standing_rect(window), None);
    assert_eq!(row_of(window), None);
    assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
}

#[test]
fn another_thread_reads_the_noted_standing_rect_but_not_the_insets() {
    const RAW: usize = 0x5a0e;
    let window_here = applied_window(RAW);
    let moved = RectI {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    note_standing(window_here.hwnd(), moved);
    std::thread::spawn(move || {
        let window = window(RAW);
        assert_eq!(standing_rect(window), Some(moved));
        assert_eq!(contract(window.hwnd(), EXPANDED), EXPANDED);
        note_standing(window.hwnd(), STANDING);
        assert_eq!(standing_rect(window), Some(moved));
    })
    .join()
    .unwrap();
}

#[test]
fn an_empty_standing_table_answers_without_taking_the_lock() {
    let table = StandingRects::new();
    let hwnd = window(0x5a0f).hwnd();
    let held = table.rows.write().unwrap();
    assert_eq!(table.get(hwnd), None);
    table.remove(hwnd);
    drop(held);

    table.set(hwnd, STANDING);
    assert_eq!(table.get(hwnd), Some(STANDING));
    table.remove(hwnd);
    let _held = table.rows.write().unwrap();
    assert_eq!(table.get(hwnd), None);
}

#[test]
fn a_poisoned_standing_table_keeps_working() {
    let table = StandingRects::new();
    let hwnd = window(0x5a10).hwnd();
    table.set(hwnd, STANDING);
    std::thread::scope(|scope| {
        let poisoner = scope.spawn(|| {
            let _held = table.rows.write().unwrap();
            panic!("poison the lock");
        });
        assert!(poisoner.join().is_err());
    });
    assert!(table.rows.is_poisoned());
    assert_eq!(table.get(hwnd), Some(STANDING));
    table.remove(hwnd);
    assert_eq!(table.get(hwnd), None);
}
