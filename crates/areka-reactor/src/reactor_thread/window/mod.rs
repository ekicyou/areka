//! reactor のスレッドで上流の部品として作る窓の区画。
// shortcut: nothing declares the window yet; remove once ReactorApp declares TextWindow and menu reads open_hwnd.
#![expect(dead_code, unused_imports)]

mod text;

pub(super) use text::{ShowLog, TextWindow, open_hwnd, replaces, show_log};
