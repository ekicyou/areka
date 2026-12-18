//! 窓が居るモニターの読み手の決定論テスト。

use super::*;

/// 本物の読みは、答えの有無にかかわらず呼んだスレッドの DPI の扱いを呼ぶ前と同じに戻す。
#[test]
fn os_monitor_of_rect_restores_dpi_context() {
    use crate::bindings::{
        AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_UNAWARE, GetThreadDpiAwarenessContext,
        SetThreadDpiAwarenessContext,
    };
    let near = ScreenRect {
        left: 0,
        top: 0,
        right: 100,
        bottom: 100,
    };
    let far = ScreenRect {
        left: 1_000_000,
        top: 1_000_000,
        right: 1_000_100,
        bottom: 1_000_100,
    };
    // SAFETY: 呼んだスレッドの DPI の扱いを変えるだけの Win32 呼び出しで、終わりに元へ戻す。
    let original = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) };
    let mut restored = Vec::new();
    for rect in [near, far] {
        let _ = os_monitor_of_rect(rect);
        // SAFETY: スレッドの DPI の扱いを読んで定数と比べるだけで、ポインターは扱わない。
        restored.push(
            unsafe {
                AreDpiAwarenessContextsEqual(
                    GetThreadDpiAwarenessContext(),
                    DPI_AWARENESS_CONTEXT_UNAWARE,
                )
            }
            .as_bool(),
        );
    }
    // SAFETY: 手前で読んだ元の扱いへ戻すだけ。
    unsafe { SetThreadDpiAwarenessContext(original) };
    assert_eq!(restored, [true, true]);
}
