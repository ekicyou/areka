//! 文章の窓の部品と、開いている文章の窓の取っ手の控え。

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use tracing::{debug, error, info, warn};
use windows_reactor::{
    Border, Button, Component, ComponentContext, KeyEventInfo, Orientation, RoutedCallback,
    ScrollViewer, StackPanel, TabView, TabViewItem, TextBlock, TextWrapping, VerticalAlignment,
    View, ViewContext, VirtualKey, WindowVisuals,
};

use crate::api::{CopyButton, TextWindowDescription};
use crate::bindings::{Clipboard, DataPackage, HWND};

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

const PADDING: f64 = 12.0;
// With the OS default size the notices wrap at about 80 characters and leave a wide blank area.
const CLIENT_WIDTH: f64 = 720.0;
const CLIENT_HEIGHT: f64 = 640.0;

fn closes_on(key: VirtualKey) -> bool {
    key == VirtualKey::ESCAPE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyState {
    Idle,
    Done,
    Failed,
}

fn copy_status(state: CopyState, button: &CopyButton) -> &str {
    match state {
        CopyState::Idle => "",
        CopyState::Done => &button.done,
        CopyState::Failed => &button.failed,
    }
}

// Flushed so the text stays on the clipboard after areka exits.
fn copy_to_clipboard(text: &str) -> windows_core::Result<()> {
    let package = DataPackage::new()?;
    package.SetText(text)?;
    Clipboard::SetContent(&package)?;
    Clipboard::Flush()
}

#[derive(Clone)]
pub(in crate::reactor_thread) enum Message {
    Opened(usize),
    TabSelected(Option<usize>),
    Copy(String),
    Close,
}

/// 文章の窓の部品。
pub(in crate::reactor_thread) struct TextWindow {
    selected: Option<usize>,
    copy: CopyState,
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
            selected: Some(0),
            copy: CopyState::Idle,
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
                    body_bytes = context
                        .input()
                        .tabs
                        .iter()
                        .map(|t| t.text.len())
                        .sum::<usize>(),
                    "[window::text::TextWindow::update] the text window opened"
                );
            }
            Message::TabSelected(selected) => self.selected = selected,
            Message::Copy(text) => match copy_to_clipboard(&text) {
                Ok(()) => {
                    self.copy = CopyState::Done;
                    debug!(
                        event = "reactor_text_window_copied",
                        "[window::text::TextWindow::update] the report line was copied"
                    );
                }
                Err(error) => {
                    self.copy = CopyState::Failed;
                    error!(
                        event = "reactor_text_window_copy_failed",
                        %error,
                        "[window::text::TextWindow::update] the report line was not copied"
                    );
                }
            },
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
        let selectable = |text: &str| {
            TextBlock::new()
                .text(text)
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap)
        };
        let items: Vec<View> = input
            .tabs
            .iter()
            .map(|tab| {
                let content = match &tab.copy {
                    Some(copy) => Border::new().on_preview_key_down(on_key.clone()).content(
                        StackPanel::new()
                            .spacing(PADDING)
                            .margin(PADDING)
                            .children((
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(PADDING)
                                    .children((
                                        Button::new().content(copy.label.as_str()).on_click(
                                            context.message(Message::Copy(copy.text.clone())),
                                        ),
                                        TextBlock::new()
                                            .text(copy_status(self.copy, copy))
                                            .vertical_alignment(VerticalAlignment::Center),
                                    )),
                                selectable(&tab.text),
                            )),
                    ),
                    None => Border::new()
                        .is_tab_stop(true)
                        .on_preview_key_down(on_key.clone())
                        .padding(PADDING)
                        .content(selectable(&tab.text)),
                };
                TabViewItem::new()
                    .header(&tab.heading)
                    .automation_name(&tab.heading)
                    .is_closable(false)
                    .content(ScrollViewer::new().content(content))
                    .into()
            })
            .collect();
        let tab_sender = context.sender();
        let tabs = TabView::new()
            .can_reorder_tabs(false)
            .is_add_tab_button_visible(false)
            .selected_index(self.selected)
            .tab_items(items)
            .on_selection_changed(move |index: Option<usize>| {
                if !tab_sender.send(Message::TabSelected(index)) {
                    warn!(
                        event = "reactor_text_window_failed",
                        step = "tab",
                        detail = "the window no longer accepts messages",
                        "[window::text::TextWindow::view] a tab change reached a closing window"
                    );
                }
            });
        // Esc pressed inside a tab's content did not reach this root on the real machine, so each
        // content root carries the same handler.
        let root = Border::new().on_preview_key_down(on_key).content(tabs);
        context.window_visuals(WindowVisuals::new().client_size(CLIENT_WIDTH, CLIENT_HEIGHT));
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
