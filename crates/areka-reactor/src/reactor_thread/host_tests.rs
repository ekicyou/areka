use super::*;

fn window(n: usize, tid: u32, visible: bool) -> TopWindow {
    TopWindow {
        hwnd: n as HWND,
        tid,
        visible,
    }
}

#[test]
fn close_goes_to_the_topmost_visible_window_outside_the_reactor_thread() {
    let reactor = 7;
    let windows = [
        window(1, reactor, true),
        window(2, 3, false),
        window(3, 3, true),
        window(4, 3, true),
    ];
    assert_eq!(close_target(reactor, &windows), Some(3 as HWND));
}

#[test]
fn close_has_no_target_when_only_reactor_or_hidden_windows_remain() {
    let reactor = 7;
    let windows = [window(1, reactor, true), window(2, 3, false)];
    assert_eq!(close_target(reactor, &windows), None);
    assert_eq!(close_target(reactor, &[]), None);
}
