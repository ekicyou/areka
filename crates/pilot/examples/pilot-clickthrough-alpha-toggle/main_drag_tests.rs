//! ドラッグの終わりのテスト。`main.rs` の末尾から `drag_tests` として読む。
//!
//! 見えない窓（`ShowWindow` しない・DComp を組まない）を作り、ドラッグ中の印を立てて
//! 終わりの合図を窓の手続きへ直接送る。

use super::*;
use crate::bindings::SendMessageW;
use event_listener::Listener;

/// ドラッグ中の窓へ `msg` を送り、印が下りて起こしが鳴ったことを確かめる。
fn assert_drag_ends_on(msg: u32) {
    let state_changed = Arc::new(Event::new());
    let dragging = Arc::new(AtomicBool::new(true));
    let window = make_window(Rc::new(AppState::new(
        state_changed.clone(),
        dragging.clone(),
    )));
    let listener = state_changed.listen();

    // SAFETY: 自分のスレッドが作った有効な窓へ同期で送る。
    unsafe {
        SendMessageW(handle_from_raw(window.hwnd()), msg, 0, 0);
    }

    assert!(
        !dragging.load(Ordering::Acquire),
        "ドラッグ中の印が下りていない"
    );
    assert!(
        listener.wait_timeout(Duration::ZERO).is_some(),
        "先に張った起こしが鳴っていない"
    );
}

#[test]
fn capture_lost_ends_drag() {
    assert_drag_ends_on(WM_CAPTURECHANGED as u32);
}

#[test]
fn button_up_ends_drag() {
    assert_drag_ends_on(WM_LBUTTONUP as u32);
}
