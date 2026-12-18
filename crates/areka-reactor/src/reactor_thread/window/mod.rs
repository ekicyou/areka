//! reactor のスレッドで上流の部品として作る窓の区画。

mod text;

pub(super) use text::{ShowLog, TextWindow, open_hwnd, replaces, show_log};
