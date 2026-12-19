//! 設定の窓の部品と、窓の中の値の決め方。

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use tracing::{error, info, warn};
use windows_reactor::{
    AutomationHeadingLevel, Border, ComboBox, Component, ComponentContext, InfoBar,
    InfoBarSeverity, KeyEventInfo, NavigationView, NavigationViewBackButtonVisible,
    NavigationViewItem, NavigationViewPaneDisplayMode, RoutedCallback, ScrollViewer, StackPanel,
    TextBlock, TextWrapping, View, ViewContext, VirtualKey, WindowVisuals,
};

use crate::api::{
    EditSerial, IntegerEntry, MAX_EXACT_INTEGER, Notice, PageRequest, SettingId, SettingsNotice,
    SettingsPage, SettingsPageId, SettingsSection, SettingsSubject, SettingsWindowDescription,
};
use crate::bindings::HWND;
use crate::reactor_thread::send_notice;

thread_local! {
    static OPEN_HWND: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// 開いている設定の窓の取っ手。
pub(in crate::reactor_thread) fn open_hwnd() -> Option<HWND> {
    OPEN_HWND.get()
}

// Upstream may create the next window before dropping the old one.
fn forget(own: Option<HWND>) {
    if own.is_some() && OPEN_HWND.get() == own {
        OPEN_HWND.set(None);
    }
}

const PADDING: f64 = 12.0;
const CLIENT_WIDTH: f64 = 720.0;
const CLIENT_HEIGHT: f64 = 560.0;

/// 通し番号つきのページの要求。番号が進んだときだけ窓はページを替える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::reactor_thread) struct PageCall {
    pub(in crate::reactor_thread) serial: u64,
    pub(in crate::reactor_thread) request: PageRequest,
}

/// 設定の窓の部品の入力。
#[derive(Clone, PartialEq)]
pub(in crate::reactor_thread) struct SettingsWindowInput {
    pub(in crate::reactor_thread) window: Rc<SettingsWindowDescription>,
    pub(in crate::reactor_thread) page: PageCall,
}

#[derive(Clone)]
pub(in crate::reactor_thread) enum Message {
    Opened(usize),
    PageSelected(SettingsPageId),
    SubjectSelected { page: SettingsPageId, index: usize },
    Close,
}

/// 設定の窓の部品。
pub(in crate::reactor_thread) struct SettingsWindow {
    page: SettingsPageId,
    page_serial: u64,
    subject_drafts: BTreeMap<SettingsPageId, (EditSerial, usize)>,
    next_serial: u64,
    created: Instant,
    own: Option<HWND>,
}

impl SettingsWindow {
    fn next_serial(&mut self) -> EditSerial {
        self.next_serial += 1;
        EditSerial(self.next_serial)
    }

    fn subject_view(
        &self,
        page: SettingsPageId,
        subject: &SettingsSubject,
        context: &ViewContext<Self>,
    ) -> View {
        let index = subject_shown(subject, self.subject_drafts.get(&page).copied());
        if subject.options.len() >= 2 {
            let sender = context.sender();
            return ComboBox::new()
                .header(subject.label.as_str())
                .automation_name(&subject.label)
                .items_source(subject.options.iter().map(String::as_str))
                .selected_index(index)
                .on_selection_changed(move |index: Option<usize>| {
                    let Some(index) = index else { return };
                    if !sender.send(Message::SubjectSelected { page, index }) {
                        warn!(
                            event = "reactor_settings_window_failed",
                            step = "subject",
                            page = page.0,
                            detail = "the window no longer accepts messages",
                            "[window::settings::SettingsWindow::subject_view] a subject change reached a closing window"
                        );
                    }
                })
                .into();
        }
        let mut rows = vec![heading(&subject.label)];
        if let Some(name) = subject.options.get(index) {
            rows.push(TextBlock::new().text(name).into());
        }
        StackPanel::new().children(rows).into()
    }
}

fn heading(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(20.0)
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

fn section_view(section: &SettingsSection) -> View {
    let mut rows = vec![heading(&section.heading)];
    rows.extend(section.notes.iter().map(|note| {
        TextBlock::new()
            .text(note)
            .text_wrapping(TextWrapping::Wrap)
            .into()
    }));
    StackPanel::new()
        .spacing(PADDING / 2.0)
        .children(rows)
        .into()
}

impl Component for SettingsWindow {
    type Input = SettingsWindowInput;
    type Message = Message;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let created = Instant::now();
        if !context.run_window(|handle| Message::Opened(handle.as_raw() as usize)) {
            error!(
                event = "reactor_settings_window_failed",
                step = "handle",
                detail = "run_window refused",
                "[window::settings::SettingsWindow::create] the window handle was not granted"
            );
        }
        Self {
            page: requested_page(input.page.request, None),
            page_serial: input.page.serial,
            subject_drafts: BTreeMap::new(),
            next_serial: 0,
            created,
            own: None,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _: &ComponentContext<Self>) {
        if input.page.serial != self.page_serial {
            self.page_serial = input.page.serial;
            self.page = requested_page(input.page.request, Some(self.page));
        }
        settle_subject_drafts(&mut self.subject_drafts, &input.window);
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Opened(raw) => {
                self.own = Some(raw as HWND);
                OPEN_HWND.set(self.own);
                info!(
                    event = "reactor_settings_window_opened",
                    open_ms = self.created.elapsed().as_millis() as u64,
                    pages = context.input().window.pages.len(),
                    "[window::settings::SettingsWindow::update] the settings window opened"
                );
                send_notice(Notice::Settings(SettingsNotice::Opened));
            }
            Message::PageSelected(page) => {
                if page != self.page {
                    self.page = page;
                    send_notice(Notice::Settings(SettingsNotice::PageSelected(page)));
                }
            }
            Message::SubjectSelected { page, index } => {
                let input = context.input();
                let Some(subject) = input
                    .window
                    .pages
                    .iter()
                    .find(|shown| shown.id == page)
                    .and_then(|shown| shown.subject.as_ref())
                else {
                    return;
                };
                if index == subject_shown(subject, self.subject_drafts.get(&page).copied()) {
                    return;
                }
                let serial = self.next_serial();
                self.subject_drafts.insert(page, (serial, index));
                send_notice(Notice::Settings(SettingsNotice::SubjectSelected {
                    page,
                    index,
                    serial,
                }));
            }
            Message::Close => {
                // Cleared before closing so a show arriving mid-close is not logged as raised.
                forget(self.own);
                if !context.close_window() {
                    warn!(
                        event = "reactor_settings_window_failed",
                        step = "close",
                        detail = "close_window refused",
                        "[window::settings::SettingsWindow::update] the window did not close on Esc"
                    );
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let window = &input.window;
        let sender = context.sender();
        let on_key = RoutedCallback::new(move |key: KeyEventInfo| {
            if key.key != VirtualKey::ESCAPE {
                return false;
            }
            if !sender.send(Message::Close) {
                warn!(
                    event = "reactor_settings_window_failed",
                    step = "close",
                    detail = "the window no longer accepts messages",
                    "[window::settings::SettingsWindow::view] Esc reached a closing window"
                );
            }
            true
        });
        let shown = page_shown(&window.pages, self.page);
        let items: Vec<View> = window
            .pages
            .iter()
            .map(|page| {
                NavigationViewItem::new()
                    .tag(page_tag(page.id))
                    .content(page.label.as_str())
                    .automation_name(&page.label)
                    .is_selected(shown.is_some_and(|shown| shown.id == page.id))
                    .into()
            })
            .collect();
        let mut rows: Vec<View> = Vec::new();
        if let Some(page) = shown {
            if let Some(subject) = &page.subject {
                rows.push(self.subject_view(page.id, subject, context));
            }
            rows.extend(page.sections.iter().map(section_view));
        }
        // Esc pressed inside the content may not reach the root, as in the text window.
        let content = ScrollViewer::new().content(
            Border::new()
                .on_preview_key_down(on_key.clone())
                .padding(PADDING)
                .content(StackPanel::new().spacing(PADDING * 2.0).children(rows)),
        );
        let tag_sender = context.sender();
        let mut navigation = NavigationView::new()
            .pane_display_mode(NavigationViewPaneDisplayMode::Left)
            .is_settings_visible(false)
            .is_pane_toggle_button_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .menu_items(items)
            .content(content)
            .on_selected_tag_changed(move |tag: Option<Rc<str>>| {
                let Some(page) = tag.as_deref().and_then(page_of_tag) else {
                    return;
                };
                if !tag_sender.send(Message::PageSelected(page)) {
                    warn!(
                        event = "reactor_settings_window_failed",
                        step = "page",
                        page = page.0,
                        detail = "the window no longer accepts messages",
                        "[window::settings::SettingsWindow::view] a page change reached a closing window"
                    );
                }
            });
        if let Some(banner) = &window.banner {
            navigation = navigation.header(
                InfoBar::new()
                    .title(&banner.title)
                    .message(&banner.message)
                    .severity(InfoBarSeverity::Informational)
                    .is_open(true)
                    .is_closable(false),
            );
        }
        let root = Border::new()
            .on_preview_key_down(on_key)
            .content(navigation);
        context.window_visuals(WindowVisuals::new().client_size(CLIENT_WIDTH, CLIENT_HEIGHT));
        context.window_frame(&window.title, root)
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        forget(self.own);
        info!(
            event = "reactor_settings_window_closed",
            "[window::settings::SettingsWindow::drop] the settings window closed"
        );
        send_notice(Notice::Settings(SettingsNotice::Closed));
    }
}

/// 記述のページから、鍵の合うページか、無ければ最初のページ。
fn page_shown(pages: &[SettingsPage], page: SettingsPageId) -> Option<&SettingsPage> {
    pages.iter().find(|p| p.id == page).or(pages.first())
}

/// 相手の選び替えに出す位置。数の外なら最初の相手。
fn subject_shown(subject: &SettingsSubject, draft: Option<(EditSerial, usize)>) -> usize {
    let index = shown(subject.selected, draft, subject.acked);
    if index < subject.options.len() {
        index
    } else {
        0
    }
}

fn settle_subject_drafts(
    drafts: &mut BTreeMap<SettingsPageId, (EditSerial, usize)>,
    new: &SettingsWindowDescription,
) {
    drafts.retain(|id, (serial, _)| {
        new.pages
            .iter()
            .find(|page| page.id == *id)
            .and_then(|page| page.subject.as_ref())
            .is_some_and(|subject| *serial > subject.acked)
    });
}

fn shown<T>(declared: T, draft: Option<(EditSerial, T)>, acked: EditSerial) -> T {
    match draft {
        Some((serial, value)) if serial > acked => value,
        _ => declared,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn settle_drafts<T>(
    drafts: &mut BTreeMap<SettingId, (EditSerial, T)>,
    old: &SettingsWindowDescription,
    new: &SettingsWindowDescription,
) {
    if subject_keys(old) != subject_keys(new) {
        drafts.clear();
        return;
    }
    let acked: BTreeMap<SettingId, EditSerial> = new
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .map(|item| (item.id, item.acked))
        .collect();
    drafts.retain(|id, (serial, _)| acked.get(id).is_some_and(|acked| *serial > *acked));
}

fn subject_keys(window: &SettingsWindowDescription) -> BTreeMap<SettingsPageId, u64> {
    window
        .pages
        .iter()
        .filter_map(|page| Some((page.id, page.subject.as_ref()?.key)))
        .collect()
}

#[cfg_attr(not(test), allow(dead_code))]
fn slider_value(value: f64, min: u32, max: u32) -> u32 {
    // f64::max/min return the other operand for NaN, so NaN lands on min.
    value.round().max(f64::from(min)).min(f64::from(max)) as u32
}

#[cfg_attr(not(test), allow(dead_code))]
fn integer_entry(value: Option<f64>) -> IntegerEntry {
    match value {
        Some(v) if v.fract() == 0.0 && (0.0..=MAX_EXACT_INTEGER as f64).contains(&v) => {
            IntegerEntry::Value(v as u64)
        }
        _ => IntegerEntry::NotInteger,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn preset_index(value: u32, presets: &[u32]) -> Option<usize> {
    presets.iter().position(|&p| p == value)
}

fn requested_page(request: PageRequest, open: Option<SettingsPageId>) -> SettingsPageId {
    match (request, open) {
        (PageRequest::Keep(_), Some(current)) => current,
        (PageRequest::Keep(page) | PageRequest::Select(page), _) => page,
    }
}

fn page_tag(id: SettingsPageId) -> String {
    id.0.to_string()
}

fn page_of_tag(tag: &str) -> Option<SettingsPageId> {
    tag.parse().ok().map(SettingsPageId)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
