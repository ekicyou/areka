//! reactor のスレッドで上流の部品として作る窓の区画。

mod settings;
mod text;

pub(super) use text::{
    ShowLog, TextWindow, TextWindowInput, open_hwnd, open_hwnds, replaces, show_log, showable,
};
