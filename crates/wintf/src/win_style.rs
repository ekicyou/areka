use core::ops::{BitAnd, BitOr, BitOrAssign};
use std::ptr::null_mut;

use windows_core::Result;

use crate::api::*;
use crate::bindings::{
    GWL_EXSTYLE, HWND, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

//================================================================================
// 窓の旗（窓の型・拡張の型・位置の指令）
//================================================================================

macro_rules! window_flags {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
        #[repr(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// `other` の立っている旗がすべて立っているか。
            #[inline]
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
        }

        impl BitOr for $name {
            type Output = Self;
            #[inline]
            fn bitor(self, rhs: Self) -> Self {
                Self(self.0 | rhs.0)
            }
        }

        impl BitOrAssign for $name {
            #[inline]
            fn bitor_assign(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }
        }

        impl BitAnd for $name {
            type Output = Self;
            #[inline]
            fn bitand(self, rhs: Self) -> Self {
                Self(self.0 & rhs.0)
            }
        }
    };
}

window_flags!(
    /// 窓の型の旗（Win32 の `WS_*`）。
    WindowStyleFlags
);
window_flags!(
    /// 窓の拡張の型の旗（Win32 の `WS_EX_*`）。
    WindowExStyleFlags
);
window_flags!(
    /// 窓の位置の指令の旗（Win32 の `SWP_*`）。
    SetWindowPosFlags
);

/// 枠の作り直しだけを伝える `SetWindowPos` の旗（位置・大きさ・重なり・活性は変えない）。
const FRAME_CHANGED_ONLY: u32 =
    (SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) as u32;

//================================================================================
// クリック透過（WS_EX_TRANSPARENT 動的トグル）
//================================================================================

/// 対象 HWND の `WS_EX_TRANSPARENT` を `transparent` フラグに一致させ、`FRAMECHANGED` で反映する。
/// 他の ex-style ビット（`WS_EX_LAYERED` 等）には触れない。
pub(crate) fn apply_click_through(hwnd: HWND, transparent: bool) -> Result<()> {
    let current = get_window_long_ptr(hwnd, GWL_EXSTYLE)?;
    let mask = WS_EX_TRANSPARENT as isize;
    let next = if transparent {
        current | mask
    } else {
        current & !mask
    };
    set_window_long_ptr(hwnd, GWL_EXSTYLE, next)?;

    // SAFETY: Win32 境界。SetWindowPos に安全ラッパは無いため直接呼ぶ。所有権・寿命に影響しない。
    unsafe {
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, FRAME_CHANGED_ONLY).ok()?;
    }
    Ok(())
}

/// 対象 HWND に `WS_EX_LAYERED` を同伴フラグとして立てる（クリック透過の必須条件）。
///
/// DComp（`WS_EX_NOREDIRECTIONBITMAP`）窓では `WS_EX_TRANSPARENT` 単独ではマウス透過が
/// 効かず窓が全クリックを吸う。`WS_EX_LAYERED` を併設して初めて別プロセス透過が成立し、
/// DComp 描画は消えずに共存する（`crates/pilot/examples/pilot-clickthrough-alpha-toggle/REPORT.md`）。
///
/// LAYERED ビットを立てるだけで（落とさない・冪等）、レイヤード描画
/// （`UpdateLayeredWindow`／`SetLayeredWindowAttributes`）は呼ばない。
/// 既に立っている場合は Win32 を呼ばずに `Ok(())` を返す。
pub(crate) fn apply_layered_companion(hwnd: HWND) -> Result<()> {
    let current = get_window_long_ptr(hwnd, GWL_EXSTYLE)?;
    let mask = WS_EX_LAYERED as isize;
    if current & mask != 0 {
        return Ok(());
    }
    set_window_long_ptr(hwnd, GWL_EXSTYLE, current | mask)?;

    // SAFETY: Win32 境界。SetWindowPos に安全ラッパは無いため直接呼ぶ。所有権・寿命に影響しない。
    unsafe {
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, FRAME_CHANGED_ONLY).ok()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{
        SWP_SHOWWINDOW, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
        WS_POPUP, WS_VISIBLE,
    };

    //================================================================================
    // 旗の型: 組み合わせの値が Win32 の値と同じ
    //================================================================================

    #[test]
    fn window_style_flags_combine_to_the_win32_values() {
        let popup = WindowStyleFlags(WS_POPUP);
        let visible = WindowStyleFlags(WS_VISIBLE as u32);
        let mut style = popup | visible;
        assert_eq!(style.0, 0x9000_0000);
        assert!(style.contains(popup) && style.contains(visible));
        assert!(!style.contains(WindowStyleFlags(WS_CHILD as u32)));
        style |= WindowStyleFlags(WS_CHILD as u32);
        assert_eq!(style.0, 0xD000_0000);
        assert_eq!((style & popup).0, 0x8000_0000);
        assert_eq!(WindowStyleFlags::default().0, 0);
    }

    #[test]
    fn window_ex_style_flags_combine_to_the_win32_values() {
        let ex = WindowExStyleFlags(WS_EX_TOOLWINDOW as u32)
            | WindowExStyleFlags(WS_EX_NOREDIRECTIONBITMAP as u32)
            | WindowExStyleFlags(WS_EX_NOACTIVATE as u32)
            | WindowExStyleFlags(WS_EX_LAYERED as u32);
        assert_eq!(ex.0, 0x0828_0080);
        assert!(ex.contains(WindowExStyleFlags(WS_EX_LAYERED as u32)));
        assert!(!ex.contains(WindowExStyleFlags(WS_EX_TRANSPARENT as u32)));
    }

    #[test]
    fn set_window_pos_flags_combine_to_the_win32_values() {
        assert_eq!(FRAME_CHANGED_ONLY, 0x0037);
        let flags = SetWindowPosFlags(SWP_NOMOVE as u32)
            | SetWindowPosFlags(SWP_NOSIZE as u32)
            | SetWindowPosFlags(SWP_NOACTIVATE as u32)
            | SetWindowPosFlags(SWP_SHOWWINDOW as u32);
        assert_eq!(flags.0, 0x0053);
        assert!(flags.contains(SetWindowPosFlags(SWP_NOSIZE as u32)));
        assert!(!flags.contains(SetWindowPosFlags(SWP_NOZORDER as u32)));
    }

    //================================================================================
    // apply_click_through: WS_EX_TRANSPARENT 動的トグル
    //================================================================================

    #[test]
    fn apply_click_through_toggles_only_transparent_bit() {
        let initial_ex = (WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP) as u32;

        with_test_window(initial_ex, WS_POPUP, None, |hwnd| {
            let before =
                get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style before") as u32;
            assert_eq!(
                before & WS_EX_TRANSPARENT as u32,
                0,
                "TRANSPARENT must start clear"
            );
            let non_transparent_before = before & !WS_EX_TRANSPARENT as u32;

            apply_click_through(hwnd, true).expect("apply true");
            let on = get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style on") as u32;
            assert_ne!(
                on & WS_EX_TRANSPARENT as u32,
                0,
                "TRANSPARENT must be set after true"
            );
            assert_eq!(
                on & !WS_EX_TRANSPARENT as u32,
                non_transparent_before,
                "non-TRANSPARENT bits must be preserved after ON"
            );

            apply_click_through(hwnd, false).expect("apply false");
            let off = get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style off") as u32;
            assert_eq!(
                off & WS_EX_TRANSPARENT as u32,
                0,
                "TRANSPARENT must be clear after false"
            );
            assert_eq!(
                off & !WS_EX_TRANSPARENT as u32,
                non_transparent_before,
                "non-TRANSPARENT bits must be preserved after OFF"
            );

            apply_click_through(hwnd, false).expect("apply false idempotent");
            let off2 = get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style off2") as u32;
            assert_eq!(off2, off, "idempotent OFF must not change ex-style");
        });
    }

    #[test]
    fn apply_click_through_null_hwnd_returns_err() {
        // 無効 HWND では GetWindowLongPtrW が失敗し Err が伝播する（ウィンドウ生成不要）
        assert!(apply_click_through(null_mut(), true).is_err());
    }

    //================================================================================
    // apply_layered_companion: WS_EX_LAYERED 同伴フラグ（pilot 必須条件）
    //================================================================================

    #[test]
    fn apply_layered_companion_sets_layered_and_preserves_other_bits() {
        let initial_ex = (WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP) as u32;

        with_test_window(initial_ex, WS_POPUP, None, |hwnd| {
            let before =
                get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style before") as u32;
            assert_eq!(before & WS_EX_LAYERED as u32, 0, "LAYERED must start clear");
            let non_layered_before = before & !WS_EX_LAYERED as u32;

            apply_layered_companion(hwnd).expect("apply companion");
            let on = get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style on") as u32;
            assert_ne!(
                on & WS_EX_LAYERED as u32,
                0,
                "LAYERED must be set after companion"
            );
            assert_eq!(
                on & !WS_EX_LAYERED as u32,
                non_layered_before,
                "non-LAYERED bits must be preserved"
            );

            // 既に立っていれば API を撃たない経路。
            apply_layered_companion(hwnd).expect("apply companion idempotent");
            let on2 = get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style on2") as u32;
            assert_eq!(on2, on, "idempotent companion must not change ex-style");

            apply_click_through(hwnd, true).expect("toggle on");
            let toggled =
                get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("read ex-style toggled") as u32;
            assert_ne!(
                toggled & WS_EX_LAYERED as u32,
                0,
                "LAYERED must survive TRANSPARENT toggle"
            );
            assert_ne!(
                toggled & WS_EX_TRANSPARENT as u32,
                0,
                "TRANSPARENT must be set"
            );
        });
    }

    #[test]
    fn apply_layered_companion_null_hwnd_returns_err() {
        // 無効 HWND では GetWindowLongPtrW が失敗し Err が伝播する（ウィンドウ生成不要）
        assert!(apply_layered_companion(null_mut()).is_err());
    }
}

#[cfg(test)]
#[path = "win_style_accept_files_tests.rs"]
mod accept_files_tests;
