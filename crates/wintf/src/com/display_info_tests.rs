use super::*;

#[test]
fn os_build_is_read() {
    assert!(os_build().is_some_and(|b| b > 0));
}

// 届いた通知で `notify` が呼ばれることは実機の画面の操作でしか起こせない。ここでは購読が
// 付いて外れるまでを見る。
#[test]
fn real_window_is_watched_on_new_windows() {
    if os_build().is_some_and(|b| b < FIRST_BUILD_WITH_INTEROP) {
        return;
    }
    std::thread::spawn(|| {
        crate::api::with_test_window(0, crate::bindings::WS_POPUP, None, |hwnd| {
            let watch = subscribe(hwnd, || {});
            assert!(watch.is_ok(), "{:?}", watch.err());
        });
    })
    .join()
    .unwrap();
}

#[test]
fn invalid_window_is_not_watched() {
    assert!(watch_advanced_color(WindowHandle::from_raw(core::ptr::null_mut()), || {}).is_none());
}
