//! `with_com_initialized` が自分で初期化に成功したときだけ後始末する檻。

use crate::bindings::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use super::with_com_initialized;

/// STA で初期化済みの糸で呼んだ後も、その糸の COM は初期化されたまま
/// （もう一度の `CoInitializeEx(STA)` が `S_FALSE`＝すでに初期化済み）。
#[test]
fn with_com_initialized_keeps_an_already_initialized_sta_thread() {
    std::thread::spawn(|| {
        // SAFETY: 予約の引数は null が決まり。後始末は下でこの糸で呼ぶ。
        let first =
            unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED as u32) };
        assert_eq!(first, crate::bindings::S_OK);

        with_com_initialized(|| {});

        // SAFETY: 同上。
        let again =
            unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED as u32) };
        assert_eq!(again, crate::bindings::S_FALSE);
        // SAFETY: この糸で成功した 2 回の `CoInitializeEx` の後始末。
        unsafe {
            CoUninitialize();
            CoUninitialize();
        }
    })
    .join()
    .unwrap();
}
