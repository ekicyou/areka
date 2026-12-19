//! reactor のスレッドで上流の部品として作る窓の区画。

// Declared on the reactor thread by the app; until then nothing names the window.
#[allow(dead_code)]
mod settings;
mod text;

pub(super) use text::{
    ShowLog, TextWindow, TextWindowInput, open_hwnd, open_hwnds, replaces, show_log, showable,
};
