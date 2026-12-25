//! 窓の指令の組み立てと、空のキューの流しのテスト。

use super::*;

#[test]
fn test_set_window_pos_command_new_stores_all_fields() {
    let hwnd = WindowHandle::from_raw(0x1000 as *mut _);
    let after = WindowHandle::from_raw(0x2000 as *mut _);
    let flags = SetWindowPosFlags(SWP_NOACTIVATE as u32);
    let cmd = SetWindowPosCommand::new(hwnd, 10, 20, 300, 400, flags, Some(after));
    assert_eq!(cmd.hwnd.as_raw(), hwnd.as_raw());
    assert_eq!(cmd.x, 10);
    assert_eq!(cmd.y, 20);
    assert_eq!(cmd.width, 300);
    assert_eq!(cmd.height, 400);
    assert_eq!(cmd.flags, flags);
    assert_eq!(
        cmd.hwnd_insert_after.map(WindowHandle::as_raw),
        Some(after.as_raw())
    );
}

#[test]
fn test_set_window_pos_command_new_allows_none_insert_after() {
    let cmd = SetWindowPosCommand::new(
        WindowHandle::from_raw(0x1 as *mut _),
        0,
        0,
        0,
        0,
        SetWindowPosFlags(0),
        None,
    );
    assert!(cmd.hwnd_insert_after.is_none());
}

#[test]
fn test_is_self_initiated_false_at_rest() {
    // SELF_INITIATED_DEPTH はスレッド局所なので、このテストスレッドで
    // guarded_set_window_pos を呼ばない限り 0 のまま。直列化の錠は要らない
    // （スレッド局所であることの検査は `command_threadlocal_tests.rs`）。
    assert!(!is_self_initiated());
}

#[test]
fn test_flush_empty_queue_is_noop() {
    // 空キューの flush は SetWindowPos を呼ばずパニックしない（キューは thread_local で、
    // このテストは enqueue しないので空）。
    flush_window_pos_commands();
    flush_window_pos_commands();
    assert!(!is_self_initiated());
}
