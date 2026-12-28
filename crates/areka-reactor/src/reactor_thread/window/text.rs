//! 文章の窓の部品と、開いている文章の窓の取っ手の控え。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tracing::{debug, error, info, warn};
use windows_reactor::{
    Border, Button, Callback, Color, ComboBox, Component, ComponentContext, ComponentTimer,
    ElementRef, Grid, GridLength, KeyEventInfo, RoutedCallback, ScrollViewer, TabView, TabViewItem,
    TextBlock, TextWrapping, ThemeBrush, Thickness, VerticalAlignment, View, ViewContext,
    VirtualKey, keyed,
};

use super::blocks::{self, Drawing, FailedImages};
use super::{arrow_list, bounds, held, whole_window};
use crate::api::{
    CellAlign, CopyButton, Notice, TabBody, TextTab, TextWindowDescription, TextWindowId,
};
use crate::bindings::{Clipboard, DataPackage, HWND};
use crate::reactor_thread::app;
use crate::reactor_thread::metrics::{
    BUTTON_PADDING, COMBO_MIN_WIDTH, FOOTER_LINE, MIN_TEXT_CLIENT, OUTER_SIDE, OUTER_TOP,
    PART_AROUND, PART_GAP, PART_HEIGHT, PART_WIDTH, TEXT_CLIENT,
};
use crate::reactor_thread::send_notice;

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
fn open_hwnd(id: TextWindowId) -> Option<HWND> {
    OPEN_HWNDS.with_borrow(|open| open.get(&id).copied())
}

/// 鍵の窓が開いていて、まだ閉じ始めていないか。
pub(super) fn reaches_open(id: TextWindowId) -> bool {
    open_hwnd(id).is_some_and(bounds::is_open)
}

/// 開いている文章の窓の取っ手を全部の鍵について。
pub(in crate::reactor_thread) fn open_hwnds() -> Vec<HWND> {
    OPEN_HWNDS.with_borrow(|open| open.values().copied().collect())
}

fn own(id: TextWindowId, hwnd: HWND) {
    OPEN_HWNDS.with_borrow_mut(|open| open.insert(id, hwnd));
}

fn opened(id: TextWindowId, hwnd: HWND) {
    own(id, hwnd);
    let still_open = reaches_open(id);
    held::waiting(|waiting| waiting.opened(id, still_open));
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

/// タブの中身の大きさ（バイト）。
fn body_bytes(body: &TabBody) -> usize {
    match body {
        TabBody::Plain(text) => text.len(),
        TabBody::Blocks(blocks) => blocks::text_bytes(blocks),
    }
}

/// 選べる拡大率（%）。
const ZOOMS: [u32; 8] = [50, 75, 100, 125, 150, 200, 300, 400];
/// 新しく開いた窓の拡大率（100%）の番号。
const DEFAULT_ZOOM: usize = 2;
pub(super) const BODY_FONT_SIZE: f64 = 14.0;
/// 中身は、並べ終わって画面に載るまで焦点を断る。
const FOCUS_DELAY: Duration = Duration::from_millis(50);
const FOCUS_TRIES: usize = 20;

/// 拡大率を掛けた字の大きさ。
pub(super) fn zoomed(size: f64, zoom: usize) -> f64 {
    size * f64::from(ZOOMS[zoom]) / 100.0
}

/// タブの中身。下の端の文が無い 1 つの文章は拡大率を選べないので、OS の既定の大きさのまま。
fn body_view(tab: &TextTab, drawing: Drawing<'_>) -> View {
    let text = match &tab.body {
        TabBody::Plain(text) => text,
        TabBody::Blocks(blocks) => return blocks::stack(blocks, CellAlign::Left, drawing).into(),
    };
    let text = TextBlock::new()
        .text(text)
        .is_text_selection_enabled(true)
        .text_wrapping(TextWrapping::Wrap);
    if tab.status.is_some() {
        text.font_size(zoomed(BODY_FONT_SIZE, drawing.zoom)).into()
    } else {
        text.into()
    }
}

/// タブの本文と外側の余白。
fn tab_content(tab: &TextTab, drawing: Drawing<'_>) -> Border {
    Border::new()
        .padding(Thickness::xy(OUTER_SIDE, OUTER_TOP))
        .content(body_view(tab, drawing))
}

/// 窓の下の端の行。選ばれたタブに、写すボタンも下の端の文も無ければ出さない。
fn footer(
    tabs: &[TextTab],
    selected: Option<usize>,
    zoom: usize,
    copy: CopyState,
    on_zoom: impl Fn(usize) + 'static,
    message: &dyn Fn(Message) -> Callback<()>,
) -> Option<Border> {
    let tab = tabs.get(selected?)?;
    let (part, text): (View, &str) = if let Some(button) = &tab.copy {
        let part = Button::new()
            .content(button.label.as_str())
            .padding(Thickness::new(
                BUTTON_PADDING.left,
                BUTTON_PADDING.top,
                BUTTON_PADDING.right,
                BUTTON_PADDING.bottom,
            ))
            .min_height(PART_HEIGHT)
            .vertical_alignment(VerticalAlignment::Center)
            .on_click(message(Message::Copy(button.text.clone())));
        (part.into(), copy_status(copy, button))
    } else {
        let status = tab.status.as_deref()?;
        let part = ComboBox::new()
            .automation_name("拡大率")
            .min_width(COMBO_MIN_WIDTH)
            .max_width(PART_WIDTH)
            .vertical_alignment(VerticalAlignment::Center)
            .items_source(ZOOMS.map(|percent| format!("{percent}%")))
            .selected_index(zoom)
            .on_selection_changed(move |index: Option<usize>| {
                if let Some(index) = index {
                    on_zoom(index);
                }
            });
        (arrow_list(part).into(), status)
    };
    let text = TextBlock::new()
        .text(text)
        .text_wrapping(TextWrapping::Wrap)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    Some(
        Border::new()
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::new(0.0, FOOTER_LINE, 0.0, 0.0))
            .padding(Thickness::xy(OUTER_SIDE, PART_AROUND))
            .content(
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR])
                    .column_spacing(PART_GAP)
                    .min_height(PART_HEIGHT)
                    .children((part, text)),
            ),
    )
}

/// 中身のスクロール。鍵（説明書の窓の題、設定のページ）が替わったら作り直し、先頭から見せる。
pub(super) fn scroller(key: &str, content: impl Into<View>) -> Grid {
    Grid::new().keyed_children([keyed(key, ScrollViewer::new().content(content))])
}

/// 題の帯の下の全体。タブの下に、在れば下の端の行を置く。
fn tabs_over_footer(tabs: TabView, footer: Option<Border>) -> Grid {
    let mut rows: Vec<View> = vec![tabs.into()];
    if let Some(footer) = footer {
        rows.push(footer.grid_row(1).into());
    }
    // An unpainted part is not hit, so a release there never reaches `whole_window` and WinUI focuses
    // its own scroll viewer outside this tree. Short text leaves such a part below the tabs.
    Grid::new()
        .background(Color::transparent())
        .rows([GridLength::STAR, GridLength::Auto])
        .children(rows)
}

/// 断られた焦点の頼みを、もう 1 度出すか。
fn asks_again(tries: usize) -> bool {
    tries + 1 < FOCUS_TRIES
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

#[derive(Debug, Clone, PartialEq)]
pub(in crate::reactor_thread) enum Message {
    Opened {
        hwnd: usize,
        minimum: Option<(f64, f64)>,
    },
    TabSelected(Option<usize>),
    ZoomSelected(usize),
    Copy(String),
    LinkPressed(String),
    ImageFailed(usize, String),
    Focus(usize),
    FocusRefused(usize),
    Close,
}

/// 文章の窓の部品。
pub(in crate::reactor_thread) struct TextWindow {
    id: TextWindowId,
    selected: Option<usize>,
    zoom: usize,
    failed: FailedImages,
    copy: CopyState,
    created: Instant,
    /// 上流に渡す最小の大きさ。areka が自分で答える窓では `None` のまま。
    minimum: Option<(f64, f64)>,
    own: Option<HWND>,
    /// 選ばれているタブの本文の包み。
    content: ElementRef<Border>,
    focus_timer: Option<ComponentTimer>,
}

impl TextWindow {
    fn new(id: TextWindowId, created: Instant) -> Self {
        Self {
            id,
            selected: Some(0),
            zoom: DEFAULT_ZOOM,
            failed: FailedImages::new(),
            copy: CopyState::Idle,
            created,
            minimum: None,
            own: None,
            content: ElementRef::new(),
            focus_timer: None,
        }
    }

    fn description_changed(&mut self, text: &TextWindowDescription) {
        self.selected = selected_after(self.selected, text.tabs.len());
        self.failed.clear();
    }

    fn focus_later(&mut self, tries: usize, context: &ComponentContext<Self>) {
        self.focus_timer = Some(context.set_timeout(FOCUS_DELAY, Message::Focus(tries)));
    }

    fn image_failed(&mut self, tab: usize, source: String) {
        let window = self.id.0;
        if self.failed.insert((tab, source.clone())) {
            error!(
                event = "reactor_text_window_image_failed",
                window,
                source,
                "[window::text::TextWindow::image_failed] the image could not be decoded"
            );
        }
    }
}

/// 開いた窓を、画面の作業域に収まらないときだけ 1 回直し、最小の大きさを答える。
fn fit_open_window(id: TextWindowId, hwnd: HWND) -> (f64, f64) {
    bounds::fit(hwnd, MIN_TEXT_CLIENT).unwrap_or_else(|reason| {
        warn!(
            event = "reactor_text_window_failed",
            step = "fit",
            window = id.0,
            error = reason.as_str(),
            "[window::text::fit_open_window] the window may not fit the work area"
        );
        MIN_TEXT_CLIENT
    })
}

impl Component for TextWindow {
    type Input = TextWindowInput;
    type Message = Message;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let created = Instant::now();
        let id = input.id;
        if !context.run_window(move |handle| {
            let hwnd: HWND = handle.as_raw().cast();
            Message::Opened {
                hwnd: hwnd as usize,
                minimum: bounds::keep_minimum("text", hwnd, fit_open_window(id, hwnd)),
            }
        }) {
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

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<Self>) {
        self.description_changed(&input.text);
        // WinUI moves the focus to the zoom list when the focused part goes away with the old
        // content, and then the scroll keys change the zoom instead of scrolling.
        self.focus_later(0, context);
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Opened { hwnd, minimum } => {
                let input = context.input();
                self.own = Some(hwnd as HWND);
                self.minimum = minimum;
                opened(input.id, hwnd as HWND);
                info!(
                    event = "reactor_text_window_opened",
                    window = input.id.0,
                    open_ms = self.created.elapsed().as_millis() as u64,
                    body_bytes = input
                        .text
                        .tabs
                        .iter()
                        .map(|t| body_bytes(&t.body))
                        .sum::<usize>(),
                    "[window::text::TextWindow::update] the text window opened"
                );
                // WinUI starts on the zoom list, or outside the window's parts when there is none.
                self.focus_later(0, context);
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
            Message::LinkPressed(url) => send_notice(Notice::LinkPressed { url }),
            Message::ImageFailed(tab, source) => self.image_failed(tab, source),
            Message::Focus(tries) => {
                let sender = context.sender();
                let refused = move || sender.send(Message::FocusRefused(tries));
                let on_refused = refused.clone();
                if !self.content.request_focus_result(move |taken| {
                    if taken != Ok(true) {
                        on_refused();
                    }
                }) {
                    refused();
                }
            }
            Message::FocusRefused(tries) if asks_again(tries) => {
                self.focus_later(tries + 1, context);
            }
            Message::FocusRefused(_) => warn!(
                event = "reactor_text_window_failed",
                step = "focus",
                window = self.id.0,
                detail = "the content did not take the focus",
                "[window::text::TextWindow::update] keys work again after a click in the text"
            ),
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
        let message = |message| context.message(message);
        let items: Vec<View> = input
            .text
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let drawing = Drawing {
                    tab: index,
                    zoom: self.zoom,
                    bold: false,
                    failed: &self.failed,
                    message: &message,
                };
                let mut content = tab_content(tab, drawing)
                    .is_tab_stop(true)
                    .automation_name(&tab.heading)
                    .on_preview_key_down(on_key.clone());
                if self.selected == Some(index) {
                    content = content.element_ref(&self.content);
                }
                TabViewItem::new()
                    .header(&tab.heading)
                    .automation_name(&tab.heading)
                    .is_closable(false)
                    .content(scroller(&input.text.title, content))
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
        let on_zoom = move |zoom| {
            if !zoom_sender.send(Message::ZoomSelected(zoom)) {
                warn!(
                    event = "reactor_text_window_failed",
                    step = "zoom",
                    window,
                    detail = "the window no longer accepts messages",
                    "[window::text::TextWindow::view] a zoom change reached a closing window"
                );
            }
        };
        let footer = footer(
            &input.text.tabs,
            self.selected,
            self.zoom,
            self.copy,
            on_zoom,
            &message,
        );
        // Esc pressed inside a tab's content did not reach the outermost part on the real machine,
        // so each content root carries the same handler.
        let root = tabs_over_footer(
            tabs,
            footer.map(|footer| footer.on_preview_key_down(on_key.clone())),
        );
        context.window_visuals(bounds::window_visuals(TEXT_CLIENT, self.minimum));
        whole_window(context.window_frame(&input.text.title, root), on_key).into()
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
        app::text_window_closed(self.id);
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
