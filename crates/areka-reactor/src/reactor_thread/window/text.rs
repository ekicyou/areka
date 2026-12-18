//! 文章の窓の部品と、開いている文章の窓の取っ手の控え。

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use tracing::{error, info, warn};
use windows_reactor::{
    Border, Component, ComponentContext, ElementRef, Grid, GridLength, KeyEventInfo,
    RoutedCallback, ScrollViewer, TextBlock, TextWrapping, View, ViewContext, VirtualKey,
};

use crate::api::TextWindowDescription;
use crate::bindings::HWND;

thread_local! {
    static OPEN_HWND: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// 文章の窓を開くよう頼まれたときに残す記録の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::reactor_thread) enum ShowLog {
    Raised,
    Requested,
}

/// 開いている窓が在れば前へ出した記録にする。
pub(in crate::reactor_thread) fn show_log(window_open: bool) -> ShowLog {
    if window_open {
        ShowLog::Raised
    } else {
        ShowLog::Requested
    }
}

/// 今の記述が無いか、新しい記述と違えば差し替える。
pub(in crate::reactor_thread) fn replaces(
    current: Option<&TextWindowDescription>,
    new: &TextWindowDescription,
) -> bool {
    current != Some(new)
}

/// 開いている文章の窓の取っ手。
pub(in crate::reactor_thread) fn open_hwnd() -> Option<HWND> {
    OPEN_HWND.get()
}

fn clears(stored: Option<HWND>, own: Option<HWND>) -> bool {
    own.is_some() && stored == own
}

// Upstream may create the next window before dropping the old one.
fn forget(own: Option<HWND>) {
    if clears(OPEN_HWND.get(), own) {
        OPEN_HWND.set(None);
    }
}

fn closes_on(key: VirtualKey) -> bool {
    key == VirtualKey::ESCAPE
}

#[derive(Clone)]
pub(in crate::reactor_thread) enum Message {
    Opened(usize),
    Close,
}

/// 文章の窓の部品。
pub(in crate::reactor_thread) struct TextWindow {
    body: ElementRef<Border>,
    created: Instant,
    own: Option<HWND>,
}

impl Component for TextWindow {
    type Input = Rc<TextWindowDescription>;
    type Message = Message;

    fn create(_: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let created = Instant::now();
        if !context.run_window(|handle| Message::Opened(handle.as_raw() as usize)) {
            error!(
                event = "reactor_text_window_failed",
                step = "handle",
                detail = "run_window refused",
                "[window::text::TextWindow::create] the window handle was not granted"
            );
        }
        Self {
            body: ElementRef::new(),
            created,
            own: None,
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Opened(raw) => {
                self.own = Some(raw as HWND);
                OPEN_HWND.set(self.own);
                info!(
                    event = "reactor_text_window_opened",
                    open_ms = self.created.elapsed().as_millis() as u64,
                    body_bytes = context.input().body.len(),
                    "[window::text::TextWindow::update] the text window opened"
                );
                if !self.body.request_focus() {
                    warn!(
                        event = "reactor_text_window_failed",
                        step = "focus",
                        detail = "request_focus refused",
                        "[window::text::TextWindow::update] the body did not take focus"
                    );
                }
            }
            Message::Close => {
                // Cleared before closing so a show arriving mid-close is not logged as raised.
                forget(self.own);
                if !context.close_window() {
                    warn!(
                        event = "reactor_text_window_failed",
                        step = "close",
                        detail = "close_window refused",
                        "[window::text::TextWindow::update] the window did not close on Esc"
                    );
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let sender = context.sender();
        let on_key = RoutedCallback::new(move |key: KeyEventInfo| {
            if !closes_on(key.key) {
                return false;
            }
            if !sender.send(Message::Close) {
                warn!(
                    event = "reactor_text_window_failed",
                    step = "close",
                    detail = "the window no longer accepts messages",
                    "[window::text::TextWindow::view] Esc reached a closing window"
                );
            }
            true
        });
        let header = TextBlock::new()
            .text(&input.header)
            .is_text_selection_enabled(true)
            .text_wrapping(TextWrapping::Wrap);
        let body = ScrollViewer::new().grid_row(1).content(
            Border::new()
                .is_tab_stop(true)
                .element_ref(&self.body)
                .content(
                    TextBlock::new()
                        .text(&input.body)
                        .is_text_selection_enabled(true)
                        .text_wrapping(TextWrapping::Wrap),
                ),
        );
        let root = Border::new().on_preview_key_down(on_key).content(
            Grid::new()
                .rows([GridLength::Auto, GridLength::STAR])
                .children((header, body)),
        );
        context.window_frame(&input.title, root)
    }
}

impl Drop for TextWindow {
    fn drop(&mut self) {
        forget(self.own);
        info!(
            event = "reactor_text_window_closed",
            "[window::text::TextWindow::drop] the text window closed"
        );
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
