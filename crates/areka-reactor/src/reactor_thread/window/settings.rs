//! 設定の窓の部品と、窓の中の値の決め方。

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ptr::null_mut;
use std::rc::Rc;
use std::time::Instant;

use tracing::{error, info, warn};
use windows_core::Interface;
use windows_reactor::{
    Border, ComboBox, Component, ComponentContext, FocusEventInfo, Grid, GridLength, InfoBar,
    InfoBarSeverity, KeyEventInfo, LocalSender, NavigationView, NavigationViewBackButtonVisible,
    NavigationViewItem, NavigationViewPaneDisplayMode, NumberBox, NumberBoxSpinButtonPlacementMode,
    PointerEventInfo, RoutedCallback, Slider, StackPanel, Thickness, ToggleSwitch, TooltipExt,
    VerticalAlignment, View, ViewContext, VirtualKey, WindowConstraints, WindowVisuals, keyed,
};

use super::rows::{heading, note, parts, row, text};
use super::text::scroller;
use super::whole_window;
use crate::api::{
    EditSerial, IntegerEntry, MAX_INTEGER_ENTRY, Notice, PageRequest, SettingControl, SettingId,
    SettingValue, SettingsItem, SettingsNotice, SettingsPage, SettingsPageId, SettingsSection,
    SettingsSubject, SettingsWindowDescription,
};
use crate::bindings::{
    GetClientRect, GetWindowRect, HWND, IUISettings2, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
    RECT, SWP_NOACTIVATE, SetWindowPos, UISettings,
};
use crate::reactor_thread::metrics::{
    CHOICE_WIDTH, COMBO_MIN_WIDTH, MAX_CONTENT, MIN_CLIENT, NUMBER_WIDTH, OUTER_SIDE, OUTER_TOP,
    PART_WIDTH, SECTION_GAP, SLIDER_WIDTH, SWITCH_MARGIN, TEXT_DROP, fit_to_work_area,
    minimum_size, pane_width, settings_client_size, text_width_scale,
};
use crate::reactor_thread::receiver::work_area_of;
use crate::reactor_thread::send_notice;
use crate::reactor_thread::tray_picture::monitor_dpi;

thread_local! {
    static OPEN_HWND: Cell<Option<HWND>> = const { Cell::new(None) };
    // Outlives the window: the body keeps acked serials across a close and reopen.
    static LAST_SERIAL: Cell<u64> = const { Cell::new(0) };
}

fn next_serial() -> EditSerial {
    let serial = LAST_SERIAL.get() + 1;
    LAST_SERIAL.set(serial);
    EditSerial(serial)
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

/// 通し番号つきのページの要求。番号が進んだときだけ窓はページを替える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::reactor_thread) struct PageCall {
    pub(in crate::reactor_thread) serial: u64,
    pub(in crate::reactor_thread) request: PageRequest,
}

/// ページの要求に次の通し番号を振る。
pub(in crate::reactor_thread) fn next_page_call(
    previous: Option<PageCall>,
    request: PageRequest,
) -> PageCall {
    PageCall {
        serial: previous.map_or(0, |call| call.serial) + 1,
        request,
    }
}

/// ページの無い記述は窓にしない。
pub(in crate::reactor_thread) fn has_pages(window: &SettingsWindowDescription) -> bool {
    !window.pages.is_empty()
}

/// 設定の窓の部品の入力。
#[derive(Clone, PartialEq)]
pub(in crate::reactor_thread) struct SettingsWindowInput {
    pub(in crate::reactor_thread) window: Rc<SettingsWindowDescription>,
    pub(in crate::reactor_thread) page: PageCall,
}

#[derive(Clone)]
pub(in crate::reactor_thread) enum Message {
    Opened {
        hwnd: usize,
        minimum: (f64, f64),
    },
    PageSelected(SettingsPageId),
    SubjectSelected {
        page: SettingsPageId,
        index: usize,
    },
    Changed {
        item: SettingId,
        value: SettingValue,
    },
    /// 選択欄で値を選んだ。`extra` は、そのとき一覧に在った候補に無い値。
    Picked {
        item: SettingId,
        value: u32,
        extra: Option<u32>,
    },
    Settled(SettingId),
    Close,
}

/// 設定の窓の部品。
pub(in crate::reactor_thread) struct SettingsWindow {
    page: SettingsPageId,
    page_serial: u64,
    subject_drafts: BTreeMap<SettingsPageId, (EditSerial, usize)>,
    subject_choosers: BTreeMap<SettingsPageId, Chooser<usize>>,
    drafts: BTreeMap<SettingId, (EditSerial, SettingValue)>,
    item_choosers: BTreeMap<SettingId, Chooser<u32>>,
    described: Rc<SettingsWindowDescription>,
    /// 「テキストのサイズ」で字が伸びる倍率。幅だけに掛ける。
    scale: f64,
    /// 開くときに 1 回だけ求める。同じ値を渡し続ければ、利用者が変えた大きさは戻らない。
    client_size: (f64, f64),
    /// 作業域に収めた後に決まる。それまでは窓に渡さない。
    minimum: Option<(f64, f64)>,
    created: Instant,
    own: Option<HWND>,
}

impl SettingsWindow {
    fn subject_view(
        &self,
        page: SettingsPageId,
        subject: &SettingsSubject,
        context: &ViewContext<Self>,
    ) -> View {
        let index = subject_shown(subject, self.subject_drafts.get(&page).copied());
        let part = if subject.options.len() >= 2 {
            let sender = context.sender();
            let chooser = ComboBox::new()
                .automation_name(&subject.label)
                .min_width(COMBO_MIN_WIDTH * self.scale)
                .max_width(PART_WIDTH * self.scale)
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
                });
            let rebuilds = self.subject_choosers.get(&page).map_or(0, |c| c.rebuilds);
            Grid::new()
                .keyed_children([keyed(rebuilds, chooser)])
                .into()
        } else {
            let name = subject.options.get(index).map_or("", String::as_str);
            text(name, TEXT_DROP)
        };
        row(&subject.label, TEXT_DROP, part, self.scale)
    }

    fn section_view(&self, section: &SettingsSection, context: &ViewContext<Self>) -> View {
        let mut rows = vec![heading(&section.heading)];
        rows.extend(section.notes.iter().map(|text| note(text)));
        rows.extend(
            section
                .items
                .iter()
                .map(|item| self.item_view(item, context)),
        );
        StackPanel::new().children(rows).into()
    }

    fn item_view(&self, item: &SettingsItem, context: &ViewContext<Self>) -> View {
        let id = item.id;
        let label = item.label.as_str();
        let shown = item_shown(item, self.drafts.get(&id));
        let changed = move |value| Message::Changed { item: id, value };
        let control = match &item.control {
            SettingControl::Toggle {
                on,
                on_label,
                off_label,
            } => {
                let on = match shown {
                    SettingValue::Toggle(shown) => shown,
                    _ => *on,
                };
                let sender = context.sender();
                let switch = ToggleSwitch::new()
                    .automation_name(label)
                    .margin(Thickness::new(
                        SWITCH_MARGIN.left,
                        SWITCH_MARGIN.top,
                        SWITCH_MARGIN.right,
                        SWITCH_MARGIN.bottom,
                    ))
                    .is_enabled(item.enabled)
                    .is_on(on)
                    .on_content(on_label.as_str())
                    .off_content(off_label.as_str())
                    .on_toggled(move |on: bool| {
                        post(&sender, changed(SettingValue::Toggle(on)), id)
                    });
                row(label, 0.0, switch.into(), self.scale)
            }
            SettingControl::Slider {
                min,
                max,
                value,
                suffix,
                presets,
            } => {
                let value = match shown {
                    SettingValue::Slider(shown) => shown,
                    _ => *value,
                };
                let (min, max) = (*min, *max);
                let slider_sender = context.sender();
                let slider = Slider::new()
                    .automation_name(label)
                    .is_enabled(item.enabled)
                    .width(SLIDER_WIDTH * self.scale)
                    .minimum(f64::from(min))
                    .maximum(f64::from(max))
                    .step_frequency(1.0)
                    .value(f64::from(value))
                    .on_value_changed(move |raw: f64| {
                        let value = SettingValue::Slider(slider_value(raw, min, max));
                        post(&slider_sender, changed(value), id)
                    });
                let settled = context.sender();
                let settle = move || post(&settled, Message::Settled(id), id);
                let (released, lost, canceled, focus) = (
                    settle.clone(),
                    settle.clone(),
                    settle.clone(),
                    settle.clone(),
                );
                // The field stays outside: opening its list moves the focus and would report an end.
                // Slider has no drag-completed event upstream; its wrapper hears the end instead.
                let slider = Border::new()
                    .on_pointer_released(move |_: PointerEventInfo| released())
                    .on_pointer_capture_lost(lost)
                    .on_pointer_canceled(canceled)
                    .on_key_up(RoutedCallback::new(move |_: KeyEventInfo| {
                        settle();
                        false
                    }))
                    .on_lost_focus(move |_: FocusEventInfo| focus())
                    .content(slider);
                let chooser = self.item_choosers.get(&id);
                let (choices, index) = slider_choices(value, presets, chooser.and_then(|c| c.held));
                let extra = extra_choice(&choices, presets);
                let field_sender = context.sender();
                let field = ComboBox::new()
                    .automation_name(format!("{label}の候補"))
                    .is_enabled(item.enabled)
                    .width(CHOICE_WIDTH * self.scale)
                    .items_source(choices.iter().map(|&choice| with_suffix(choice, suffix)))
                    .selected_index(index)
                    .on_selection_changed(move |index: Option<usize>| {
                        if let Some(value) = preset_value(&choices, index) {
                            post(
                                &field_sender,
                                Message::Picked {
                                    item: id,
                                    value,
                                    extra,
                                },
                                id,
                            );
                        }
                    });
                let rebuilds = chooser.map_or(0, |c| c.rebuilds);
                let field = Grid::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .keyed_children([keyed(rebuilds, field)]);
                row(
                    label,
                    TEXT_DROP,
                    parts(vec![slider.into(), field.into()]),
                    self.scale,
                )
            }
            SettingControl::Integer { value, unit } => {
                let value = match shown {
                    SettingValue::Integer(IntegerEntry::Value(shown)) => shown,
                    _ => *value,
                };
                let sender = context.sender();
                // No minimum/maximum: WinUI would clamp out-of-range entries instead of letting them be refused.
                let field = NumberBox::new()
                    .automation_name(label)
                    .is_enabled(item.enabled)
                    .width(NUMBER_WIDTH * self.scale)
                    .spin_button_placement_mode(NumberBoxSpinButtonPlacementMode::Hidden)
                    .value(Some(value as f64))
                    .on_value_changed(move |raw: Option<f64>| {
                        post(
                            &sender,
                            changed(SettingValue::Integer(integer_entry(raw))),
                            id,
                        )
                    });
                let field = match &item.hint {
                    Some(hint) => field.tooltip(hint),
                    None => field.into(),
                };
                row(
                    label,
                    TEXT_DROP,
                    parts(vec![field, text(unit, TEXT_DROP)]),
                    self.scale,
                )
            }
        };
        let mut rows = vec![control];
        rows.extend(item.notes.iter().map(|text| note(text)));
        StackPanel::new().children(rows).into()
    }
}

fn post(sender: &LocalSender<Message>, message: Message, item: SettingId) {
    if !sender.send(message) {
        warn!(
            event = "reactor_settings_window_failed",
            step = "item",
            item = item.0,
            detail = "the window no longer accepts messages",
            "[window::settings::post] an item change reached a closing window"
        );
    }
}

fn read_text_scale() -> f64 {
    let factor = UISettings::new()
        .and_then(|settings| settings.cast::<IUISettings2>())
        .and_then(|settings| settings.TextScaleFactor());
    match factor {
        Ok(factor) => text_width_scale(factor),
        Err(e) => {
            warn!(
                event = "reactor_settings_window_failed",
                step = "text_scale",
                error = %e,
                "[window::settings::read_text_scale] the widths do not follow the text size"
            );
            1.0
        }
    }
}

/// 開いた窓を、画面の作業域に収まらないときだけ 1 回直し、窓に渡す最小の大きさを答える。
fn fit_open_window(hwnd: HWND, scale: f64) -> (f64, f64) {
    try_fit(hwnd, scale).unwrap_or_else(|reason| {
        warn!(
            event = "reactor_settings_window_failed",
            step = "fit",
            error = reason.as_str(),
            "[window::settings::fit_open_window] the window may not fit the work area"
        );
        (MIN_CLIENT.0 * scale, MIN_CLIENT.1)
    })
}

fn try_fit(hwnd: HWND, scale: f64) -> Result<(f64, f64), String> {
    let refused = |call: &str| format!("{call}: {}", windows_core::Error::from_thread());
    // SAFETY: MonitorFromWindow only reads the window; a gone window gives some monitor.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST as u32) };
    let work = work_area_of(monitor).ok_or_else(|| refused("GetMonitorInfoW"))?;
    let dpi = monitor_dpi(monitor).ok_or("GetDpiForMonitor failed")?;
    let mut window = RECT::default();
    // SAFETY: `window` is writable; a gone window only makes the call fail.
    if !unsafe { GetWindowRect(hwnd, &mut window) }.as_bool() {
        return Err(refused("GetWindowRect"));
    }
    if let Some(fitted) = fit_to_work_area(window, work) {
        // SAFETY: every argument is a plain value; a gone window only makes the call fail.
        let moved = unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                fitted.left,
                fitted.top,
                fitted.right - fitted.left,
                fitted.bottom - fitted.top,
                SWP_NOACTIVATE as u32,
            )
        };
        if !moved.as_bool() {
            return Err(refused("SetWindowPos"));
        }
    }
    let mut client = RECT::default();
    // SAFETY: `client` is writable; a gone window only makes the call fail.
    if !unsafe { GetClientRect(hwnd, &mut client) }.as_bool() {
        return Err(refused("GetClientRect"));
    }
    if client.right <= 0 || client.bottom <= 0 {
        return Err("the client area is empty".to_string());
    }
    Ok(minimum_size(
        (MIN_CLIENT.0 * scale, MIN_CLIENT.1),
        (client.right, client.bottom),
        dpi,
    ))
}

impl Component for SettingsWindow {
    type Input = SettingsWindowInput;
    type Message = Message;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let created = Instant::now();
        let scale = read_text_scale();
        if !context.run_window(move |handle| {
            let hwnd: HWND = handle.as_raw().cast();
            Message::Opened {
                hwnd: hwnd as usize,
                minimum: fit_open_window(hwnd, scale),
            }
        }) {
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
            subject_choosers: BTreeMap::new(),
            drafts: BTreeMap::new(),
            item_choosers: BTreeMap::new(),
            described: input.window.clone(),
            scale,
            client_size: settings_client_size(&input.window, scale),
            minimum: None,
            created,
            own: None,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _: &ComponentContext<Self>) {
        if input.page.serial != self.page_serial {
            self.page_serial = input.page.serial;
            self.page = requested_page(input.page.request, Some(self.page));
        }
        settle_subjects(
            &mut self.subject_drafts,
            &mut self.subject_choosers,
            &self.described,
            &input.window,
        );
        settle_items(
            &mut self.drafts,
            &mut self.item_choosers,
            &self.described,
            &input.window,
        );
        self.described = input.window.clone();
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Opened { hwnd, minimum } => {
                self.own = Some(hwnd as HWND);
                self.minimum = Some(minimum);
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
                let serial = next_serial();
                self.subject_drafts.insert(page, (serial, index));
                self.subject_choosers.entry(page).or_default().waiting = Some(index);
                send_notice(Notice::Settings(SettingsNotice::SubjectSelected {
                    page,
                    index,
                    serial,
                }));
            }
            Message::Changed { item, value } => {
                let input = context.input();
                let Some(described) = find_item(&input.window, item) else {
                    return;
                };
                if value == item_shown(described, self.drafts.get(&item)) {
                    return;
                }
                let serial = next_serial();
                self.drafts.insert(item, (serial, value.clone()));
                if let SettingValue::Slider(value) = value {
                    self.item_choosers.entry(item).or_default().waiting = Some(value);
                }
                send_notice(Notice::Settings(SettingsNotice::Changed {
                    item,
                    value,
                    serial,
                }));
            }
            Message::Picked { item, value, extra } => {
                self.item_choosers.entry(item).or_default().held =
                    extra.map(|extra| (extra, value));
                let value = SettingValue::Slider(value);
                self.update(Message::Changed { item, value }, context);
                self.update(Message::Settled(item), context);
            }
            Message::Settled(item) => {
                send_notice(Notice::Settings(SettingsNotice::Settled { item }));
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
            for section in &page.sections {
                rows.push(self.section_view(section, context));
            }
        }
        // Esc pressed inside the content may not reach the root, as in the text window.
        // The cap sits on the column: a capped, left-aligned Border would shrink to its content.
        let content = scroller(
            &shown.map_or_else(String::new, |page| page_tag(page.id)),
            Grid::new()
                .columns([GridLength::STAR.max(MAX_CONTENT * self.scale)])
                .children((Border::new()
                    .on_preview_key_down(on_key.clone())
                    .padding(Thickness::xy(OUTER_SIDE, OUTER_TOP))
                    .content(StackPanel::new().spacing(SECTION_GAP).children(rows)),)),
        );
        let tag_sender = context.sender();
        let navigation = NavigationView::new()
            .pane_display_mode(NavigationViewPaneDisplayMode::Left)
            .is_settings_visible(false)
            .is_pane_toggle_button_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .open_pane_length(pane_width(&window.pages) * self.scale)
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
        let body: View = match &window.banner {
            Some(banner) => Grid::new()
                .rows([GridLength::Auto, GridLength::STAR])
                .children((
                    InfoBar::new()
                        .title(&banner.title)
                        .message(&banner.message)
                        .severity(InfoBarSeverity::Informational)
                        .is_open(true)
                        .is_closable(false),
                    navigation.grid_row(1),
                ))
                .into(),
            None => navigation.into(),
        };
        let (width, height) = self.client_size;
        let mut visuals = WindowVisuals::new().client_size(width, height);
        if let Some((min_width, min_height)) = self.minimum {
            visuals = visuals.constraints(WindowConstraints {
                min_width: Some(min_width),
                min_height: Some(min_height),
                ..Default::default()
            });
        }
        context.window_visuals(visuals);
        whole_window(context.window_frame(&window.title, body), on_key).into()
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

/// 選択欄 1 つの、作り直した回数と、利用者が選んで送った値と、一覧に残す値。
// A WinUI ComboBox returns to the item it had when its list opened if the list is dismissed, and
// reports that as a selection. Replacing it on an outside change keeps the old value from being saved.
#[derive(Debug, Default, PartialEq)]
struct Chooser<T> {
    rebuilds: u64,
    waiting: Option<T>,
    /// 選ぶ前の一覧に在った候補に無い値と、選んだ値。
    held: Option<(T, T)>,
}

impl<T: PartialEq> Chooser<T> {
    /// 新しい記述で、作り直すかを決める。`old` と `new` は出す値と `acked`、`pending` は応えの来ていない下書きが残るか。
    fn described(&mut self, pending: bool, old: (T, EditSerial), new: (T, EditSerial)) {
        if pending {
            return;
        }
        if self.waiting.as_ref() == Some(&new.0) {
            self.waiting = None;
        } else if new.1 <= old.1 && new.0 != old.0 {
            // An advanced `acked` may arrive before the value it answers, so it is no outside change.
            self.rebuilds += 1;
            self.waiting = None;
        }
    }
}

fn settle_subjects(
    drafts: &mut BTreeMap<SettingsPageId, (EditSerial, usize)>,
    choosers: &mut BTreeMap<SettingsPageId, Chooser<usize>>,
    old: &SettingsWindowDescription,
    new: &SettingsWindowDescription,
) {
    let before = drafts.clone();
    settle_subject_drafts(drafts, new);
    for page in &new.pages {
        let old = old.pages.iter().find(|old| old.id == page.id);
        let (Some(old), Some(new)) = (old.and_then(|old| old.subject.as_ref()), &page.subject)
        else {
            continue;
        };
        let draft = drafts.get(&page.id).copied();
        choosers.entry(page.id).or_default().described(
            draft.is_some(),
            (subject_shown(old, before.get(&page.id).copied()), old.acked),
            (subject_shown(new, draft), new.acked),
        );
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

fn settle_drafts<T>(
    drafts: &mut BTreeMap<SettingId, (EditSerial, T)>,
    old: &SettingsWindowDescription,
    new: &SettingsWindowDescription,
) {
    if subject_keys(old) != subject_keys(new) {
        drafts.clear();
        return;
    }
    let acked: BTreeMap<SettingId, EditSerial> =
        items(new).map(|item| (item.id, item.acked)).collect();
    drafts.retain(|id, (serial, _)| acked.get(id).is_some_and(|acked| *serial > *acked));
}

fn settle_items(
    drafts: &mut BTreeMap<SettingId, (EditSerial, SettingValue)>,
    choosers: &mut BTreeMap<SettingId, Chooser<u32>>,
    old: &SettingsWindowDescription,
    new: &SettingsWindowDescription,
) {
    let before = drafts.clone();
    settle_drafts(drafts, old, new);
    if subject_keys(old) != subject_keys(new) {
        // Both values belong to the ghost shown before; the next one may have the same zoom.
        for chooser in choosers.values_mut() {
            chooser.waiting = None;
            chooser.held = None;
        }
    }
    for item in items(new) {
        let Some(old) = find_item(old, item.id) else {
            continue;
        };
        let draft = drafts.get(&item.id);
        let (SettingValue::Slider(was), SettingValue::Slider(now)) = (
            item_shown(old, before.get(&item.id)),
            item_shown(item, draft),
        ) else {
            continue;
        };
        choosers.entry(item.id).or_default().described(
            draft.is_some(),
            (was, old.acked),
            (now, item.acked),
        );
    }
}

fn subject_keys(window: &SettingsWindowDescription) -> BTreeMap<SettingsPageId, u64> {
    window
        .pages
        .iter()
        .filter_map(|page| Some((page.id, page.subject.as_ref()?.key)))
        .collect()
}

fn slider_value(value: f64, min: u32, max: u32) -> u32 {
    // f64::max/min return the other operand for NaN, so NaN lands on min.
    value.round().max(f64::from(min)).min(f64::from(max)) as u32
}

fn integer_entry(value: Option<f64>) -> IntegerEntry {
    match value {
        Some(v) if v.fract() == 0.0 && (0.0..=MAX_INTEGER_ENTRY as f64).contains(&v) => {
            IntegerEntry::Value(v as u64)
        }
        _ => IntegerEntry::NotInteger,
    }
}

/// 選択欄に出す値の並びと、今の値の位置。`presets` は小さい順。
/// `held` は、選ぶ前の一覧に在った候補に無い値と、選んだ値。選んだ値を出している間だけ一覧に残す。
// WinUI keeps the focus on the picked entry until its closing animation ends; replacing the list
// before that throws the focus to the first control of the window.
fn slider_choices(value: u32, presets: &[u32], held: Option<(u32, u32)>) -> (Vec<u32>, usize) {
    let mut choices = presets.to_vec();
    let held = held.filter(|&(_, picked)| picked == value);
    for extra in [value].into_iter().chain(held.map(|(extra, _)| extra)) {
        if let Err(at) = choices.binary_search(&extra) {
            choices.insert(at, extra);
        }
    }
    let index = choices.partition_point(|&choice| choice < value);
    (choices, index)
}

/// 一覧に在る、候補に無い値。
fn extra_choice(choices: &[u32], presets: &[u32]) -> Option<u32> {
    choices.iter().copied().find(|it| !presets.contains(it))
}

fn preset_value(choices: &[u32], index: Option<usize>) -> Option<u32> {
    choices.get(index?).copied()
}

fn with_suffix(value: u32, suffix: &str) -> String {
    format!("{value}{suffix}")
}

fn items(window: &SettingsWindowDescription) -> impl Iterator<Item = &SettingsItem> {
    window
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
}

fn find_item(window: &SettingsWindowDescription, id: SettingId) -> Option<&SettingsItem> {
    items(window).find(|item| item.id == id)
}

fn declared_value(control: &SettingControl) -> SettingValue {
    match control {
        SettingControl::Toggle { on, .. } => SettingValue::Toggle(*on),
        SettingControl::Slider { value, .. } => SettingValue::Slider(*value),
        SettingControl::Integer { value, .. } => SettingValue::Integer(IntegerEntry::Value(*value)),
    }
}

/// 項目に出す値。下書きは同じ種類で数のときだけ使い、断られる入力は宣言の値に戻す。
fn item_shown(item: &SettingsItem, draft: Option<&(EditSerial, SettingValue)>) -> SettingValue {
    let declared = declared_value(&item.control);
    let draft = draft
        .filter(|(_, value)| {
            std::mem::discriminant(value) == std::mem::discriminant(&declared)
                && *value != SettingValue::Integer(IntegerEntry::NotInteger)
        })
        .cloned();
    shown(declared, draft, item.acked)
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
