//! 文章の窓の部品と、開いている文章の窓の取っ手の控え。

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use tracing::{debug, error, info, warn};
use windows_reactor::{
    Border, Button, ComboBox, Component, ComponentContext, Grid, GridLength, KeyEventInfo,
    Orientation, RoutedCallback, ScrollViewer, StackPanel, TabView, TabViewItem, TextBlock,
    TextWrapping, VerticalAlignment, View, ViewContext, VirtualKey, WindowVisuals,
};

use crate::api::{
    Block, BlockBody, CopyButton, TabBody, TextTab, TextWindowDescription, TextWindowId,
};
use crate::bindings::{Clipboard, DataPackage, HWND};

thread_local! {
    static OPEN_HWNDS: RefCell<BTreeMap<TextWindowId, HWND>> = const { RefCell::new(BTreeMap::new()) };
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

/// タブの無い記述は窓にしない。
pub(in crate::reactor_thread) fn showable(window: &TextWindowDescription) -> bool {
    !window.tabs.is_empty()
}

/// 記述が替わった後に選ぶタブ。数の内なら残し、外なら最初のタブ。
fn selected_after(selected: Option<usize>, tabs: usize) -> Option<usize> {
    match selected {
        Some(index) if index < tabs => Some(index),
        _ => Some(0),
    }
}

/// 鍵の開いている文章の窓の取っ手。
pub(in crate::reactor_thread) fn open_hwnd(id: TextWindowId) -> Option<HWND> {
    OPEN_HWNDS.with_borrow(|open| open.get(&id).copied())
}

/// 開いている文章の窓の取っ手を全部の鍵について。
pub(in crate::reactor_thread) fn open_hwnds() -> Vec<HWND> {
    OPEN_HWNDS.with_borrow(|open| open.values().copied().collect())
}

fn own(id: TextWindowId, hwnd: HWND) {
    OPEN_HWNDS.with_borrow_mut(|open| open.insert(id, hwnd));
}

fn clears(stored: Option<HWND>, own: Option<HWND>) -> bool {
    own.is_some() && stored == own
}

// Upstream may create the next window before dropping the old one.
fn forget(id: TextWindowId, own: Option<HWND>) {
    OPEN_HWNDS.with_borrow_mut(|open| {
        if clears(open.get(&id).copied(), own) {
            open.remove(&id);
        }
    });
}

/// 1 つの文章として出す字。
fn shown_text(body: &TabBody) -> Cow<'_, str> {
    match body {
        TabBody::Plain(text) => Cow::Borrowed(text),
        TabBody::Blocks(blocks) => Cow::Owned(blocks_text(blocks)),
    }
}

fn blocks_text(blocks: &[Block]) -> String {
    let lines: Vec<String> = blocks
        .iter()
        .filter_map(|block| match &block.body {
            BlockBody::Text(runs) => Some(runs.iter().map(|run| run.text.as_str()).collect()),
            BlockBody::Code(text) | BlockBody::Link { text, .. } => Some(text.clone()),
            BlockBody::Table { rows, .. } => Some(
                rows.iter()
                    .flatten()
                    .map(|cell| blocks_text(cell))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            BlockBody::Image(_) | BlockBody::Rule => None,
        })
        .collect();
    lines.join("\n")
}

const PADDING: f64 = 12.0;
// With the OS default size the notices wrap at about 80 characters and leave a wide blank area.
const CLIENT_WIDTH: f64 = 720.0;
const CLIENT_HEIGHT: f64 = 640.0;

/// 選べる拡大率（%）。
const ZOOMS: [u32; 8] = [50, 75, 100, 125, 150, 200, 300, 400];
/// 新しく開いた窓の拡大率（100%）の番号。
const DEFAULT_ZOOM: usize = 2;
const BODY_FONT_SIZE: f64 = 14.0;

/// 拡大率を掛けた字の大きさ。
fn zoomed(size: f64, zoom: usize) -> f64 {
    size * f64::from(ZOOMS[zoom]) / 100.0
}

/// 1 つの文章のタブの字。下の端の文が無いタブは拡大率を選べないので、OS の既定の大きさのまま。
fn text_view(tab: &TextTab, zoom: usize) -> View {
    let text = TextBlock::new()
        .text(&*shown_text(&tab.body))
        .is_text_selection_enabled(true)
        .text_wrapping(TextWrapping::Wrap);
    if tab.status.is_some() {
        text.font_size(zoomed(BODY_FONT_SIZE, zoom)).into()
    } else {
        text.into()
    }
}

/// 窓の下の端の拡大率の選択と文。選ばれたタブに下の端の文が無ければ出さない。
fn footer(
    tabs: &[TextTab],
    selected: Option<usize>,
    zoom: usize,
    on_zoom: impl Fn(usize) + 'static,
) -> Option<View> {
    let status = tabs.get(selected?)?.status.as_deref()?;
    let zooms = ComboBox::new()
        .automation_name("拡大率")
        .items_source(ZOOMS.map(|percent| format!("{percent}%")))
        .selected_index(zoom)
        .on_selection_changed(move |index: Option<usize>| {
            if let Some(index) = index {
                on_zoom(index);
            }
        });
    let status = TextBlock::new()
        .text(status)
        .text_wrapping(TextWrapping::Wrap)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    Some(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(PADDING)
            .children((zooms, status))
            .into(),
    )
}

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

/// 文章の窓の部品の入力。
#[derive(Clone, PartialEq)]
pub(in crate::reactor_thread) struct TextWindowInput {
    pub(in crate::reactor_thread) id: TextWindowId,
    pub(in crate::reactor_thread) text: Rc<TextWindowDescription>,
}

#[derive(Clone)]
pub(in crate::reactor_thread) enum Message {
    Opened(usize),
    TabSelected(Option<usize>),
    ZoomSelected(usize),
    Copy(String),
    Close,
}

/// 文章の窓の部品。
pub(in crate::reactor_thread) struct TextWindow {
    id: TextWindowId,
    selected: Option<usize>,
    zoom: usize,
    copy: CopyState,
    created: Instant,
    own: Option<HWND>,
}

impl TextWindow {
    fn new(id: TextWindowId, created: Instant) -> Self {
        Self {
            id,
            selected: Some(0),
            zoom: DEFAULT_ZOOM,
            copy: CopyState::Idle,
            created,
            own: None,
        }
    }

    fn description_changed(&mut self, text: &TextWindowDescription) {
        self.selected = selected_after(self.selected, text.tabs.len());
    }
}

impl Component for TextWindow {
    type Input = TextWindowInput;
    type Message = Message;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let created = Instant::now();
        if !context.run_window(|handle| Message::Opened(handle.as_raw() as usize)) {
            error!(
                event = "reactor_text_window_failed",
                step = "handle",
                window = input.id.0,
                detail = "run_window refused",
                "[window::text::TextWindow::create] the window handle was not granted"
            );
        }
        Self::new(input.id, created)
    }

    fn input_changed(&mut self, input: &Self::Input, _: &ComponentContext<Self>) {
        self.description_changed(&input.text);
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Opened(raw) => {
                let input = context.input();
                self.own = Some(raw as HWND);
                own(input.id, raw as HWND);
                info!(
                    event = "reactor_text_window_opened",
                    window = input.id.0,
                    open_ms = self.created.elapsed().as_millis() as u64,
                    body_bytes = input
                        .text
                        .tabs
                        .iter()
                        .map(|t| shown_text(&t.body).len())
                        .sum::<usize>(),
                    "[window::text::TextWindow::update] the text window opened"
                );
            }
            Message::TabSelected(selected) => self.selected = selected,
            Message::ZoomSelected(zoom) => self.zoom = zoom,
            Message::Copy(text) => match copy_to_clipboard(&text) {
                Ok(()) => {
                    self.copy = CopyState::Done;
                    debug!(
                        event = "reactor_text_window_copied",
                        window = self.id.0,
                        "[window::text::TextWindow::update] the report line was copied"
                    );
                }
                Err(error) => {
                    self.copy = CopyState::Failed;
                    error!(
                        event = "reactor_text_window_copy_failed",
                        window = self.id.0,
                        %error,
                        "[window::text::TextWindow::update] the report line was not copied"
                    );
                }
            },
            Message::Close => {
                // Cleared before closing so a show arriving mid-close is not logged as raised.
                forget(self.id, self.own);
                if !context.close_window() {
                    warn!(
                        event = "reactor_text_window_failed",
                        step = "close",
                        window = self.id.0,
                        detail = "close_window refused",
                        "[window::text::TextWindow::update] the window did not close on Esc"
                    );
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let window = self.id.0;
        let sender = context.sender();
        let on_key = RoutedCallback::new(move |key: KeyEventInfo| {
            if !closes_on(key.key) {
                return false;
            }
            if !sender.send(Message::Close) {
                warn!(
                    event = "reactor_text_window_failed",
                    step = "close",
                    window,
                    detail = "the window no longer accepts messages",
                    "[window::text::TextWindow::view] Esc reached a closing window"
                );
            }
            true
        });
        let items: Vec<View> = input
            .text
            .tabs
            .iter()
            .map(|tab| {
                let mut rows: Vec<View> = Vec::new();
                if let Some(copy) = &tab.copy {
                    rows.push(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(PADDING)
                            .children((
                                Button::new()
                                    .content(copy.label.as_str())
                                    .on_click(context.message(Message::Copy(copy.text.clone()))),
                                TextBlock::new()
                                    .text(copy_status(self.copy, copy))
                                    .vertical_alignment(VerticalAlignment::Center),
                            ))
                            .into(),
                    );
                }
                rows.push(text_view(tab, self.zoom));
                let content = Border::new()
                    .is_tab_stop(true)
                    .on_preview_key_down(on_key.clone())
                    .padding(PADDING)
                    .content(StackPanel::new().spacing(PADDING).children(rows));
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
                        window,
                        detail = "the window no longer accepts messages",
                        "[window::text::TextWindow::view] a tab change reached a closing window"
                    );
                }
            });
        let zoom_sender = context.sender();
        let footer = footer(&input.text.tabs, self.selected, self.zoom, move |zoom| {
            if !zoom_sender.send(Message::ZoomSelected(zoom)) {
                warn!(
                    event = "reactor_text_window_failed",
                    step = "zoom",
                    window,
                    detail = "the window no longer accepts messages",
                    "[window::text::TextWindow::view] a zoom change reached a closing window"
                );
            }
        });
        // Esc pressed inside a tab's content did not reach this root on the real machine, so each
        // content root carries the same handler.
        let mut rows: Vec<View> = vec![tabs.into()];
        if let Some(footer) = footer {
            rows.push(
                Border::new()
                    .on_preview_key_down(on_key.clone())
                    .padding(PADDING)
                    .grid_row(1)
                    .content(footer)
                    .into(),
            );
        }
        let root = Border::new().on_preview_key_down(on_key).content(
            Grid::new()
                .rows([GridLength::STAR, GridLength::Auto])
                .children(rows),
        );
        context.window_visuals(WindowVisuals::new().client_size(CLIENT_WIDTH, CLIENT_HEIGHT));
        context.window_frame(&input.text.title, root)
    }
}

impl Drop for TextWindow {
    fn drop(&mut self) {
        forget(self.id, self.own);
        info!(
            event = "reactor_text_window_closed",
            window = self.id.0,
            "[window::text::TextWindow::drop] the text window closed"
        );
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
