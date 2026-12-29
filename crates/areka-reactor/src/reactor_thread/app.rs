//! windows-reactor の Application の実装。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use tracing::{debug, error, info, warn};
use windows_core::Interface;
use windows_reactor::{
    App, Application, ApplicationContext, ApplicationView, ApplicationViewContext, LocalSender,
    NotifyIcon,
};

use super::Waker;
use super::metrics::COMPACT_SIZES;
use super::window::{
    self, PageCall, SettingsWindow, SettingsWindowInput, ShowLog, TextWindow, TextWindowInput,
};
use crate::api::{PageRequest, SettingsWindowDescription, TextWindowDescription, TextWindowId};
use crate::bindings::{
    Application as XamlApplication, DispatcherQueue, DispatcherQueueHandler, ResourceDictionary,
    XamlReader,
};

const ICON_KEY: &str = "areka";
const SETTINGS_KEY: &str = "settings";
const E_ILLEGAL_METHOD_CALL: windows_core::HRESULT = windows_core::HRESULT(0x8000_000E_u32 as i32);

/// 上流の入口へ渡すもの。
pub(super) struct Entry {
    pub(super) icon_path: PathBuf,
    pub(super) tooltip: String,
    /// 作るときに起こしの口を置く控え。
    pub(super) waker: Arc<OnceLock<Waker>>,
    /// 作るときに予約する、土台の窓を作る仕事。
    pub(super) build_host: fn(),
    /// 起こされるたびに reactor のスレッドで呼ぶ仕事。
    pub(super) on_wake: fn(),
}

#[derive(Default)]
struct Slot {
    sender: Option<LocalSender<Message>>,
    create_failure: Option<windows_core::Error>,
}

thread_local! {
    static SLOT: RefCell<Slot> = RefCell::new(Slot::default());
}

/// 上流の入口を走らせ、終了のメッセージを受けて戻るまで返らない。
pub(super) fn run(entry: Entry) -> windows_core::Result<()> {
    let result = App::run_application::<ReactorApp>(entry);
    let slot = SLOT.take();
    result?;
    slot.create_failure.map_or(Ok(()), Err)
}

/// 走っている入口に終了を頼む。入口の外では何もしない。
pub(super) fn request_exit() {
    let sent = SLOT.with_borrow(|slot| slot.sender.as_ref().map(|s| s.send(Message::Exit)));
    if sent == Some(false) {
        warn!("[app::request_exit] the application no longer accepts messages");
    }
}

/// 文章の窓を開くか前へ出すよう、走っている入口に頼む。送れなければ記録だけ残す。
pub(super) fn show_text_window(id: TextWindowId, window: Box<TextWindowDescription>) {
    let sent = SLOT.with_borrow(|slot| {
        slot.sender
            .as_ref()
            .is_some_and(|s| s.send(Message::ShowTextWindow(id, window)))
    });
    if !sent {
        error!(
            event = "reactor_text_window_failed",
            step = "send",
            window = id.0,
            detail = "the application does not accept messages",
            "[app::show_text_window] the text window was not requested"
        );
    }
}

/// 文章の窓が閉じたことを、走っている入口に知らせる。areka の終わりで送れなければ記録だけ残す。
pub(super) fn text_window_closed(id: TextWindowId) {
    let sent = SLOT.with_borrow(|slot| {
        slot.sender
            .as_ref()
            .is_some_and(|s| s.send(Message::TextWindowClosed(id)))
    });
    if !sent {
        debug!(
            event = "reactor_text_window_release_skipped",
            window = id.0,
            "[app::text_window_closed] the application is ending"
        );
    }
}

/// 設定の窓を開くか前へ出すよう、走っている入口に頼む。送れなければ記録だけ残す。
pub(super) fn show_settings_window(window: Box<SettingsWindowDescription>, page: PageRequest) {
    send_settings(Message::ShowSettings(window, page), "show_settings_window");
}

/// 設定の窓の中身だけを替えるよう、走っている入口に頼む。送れなければ記録だけ残す。
pub(super) fn refresh_settings_window(window: Box<SettingsWindowDescription>) {
    send_settings(Message::RefreshSettings(window), "refresh_settings_window");
}

fn send_settings(message: Message, job: &'static str) {
    let sent = SLOT.with_borrow(|slot| slot.sender.as_ref().is_some_and(|s| s.send(message)));
    if !sent {
        error!(
            event = "reactor_settings_window_failed",
            step = "send",
            job,
            detail = "the application does not accept messages",
            "[app::send_settings] the settings window job was not delivered"
        );
    }
}

enum Message {
    Exit,
    ShowTextWindow(TextWindowId, Box<TextWindowDescription>),
    TextWindowClosed(TextWindowId),
    ShowSettings(Box<SettingsWindowDescription>, PageRequest),
    RefreshSettings(Box<SettingsWindowDescription>),
}

struct SettingsSlot {
    window: Rc<SettingsWindowDescription>,
    page: PageCall,
}

struct ReactorApp {
    texts: BTreeMap<TextWindowId, Rc<TextWindowDescription>>,
    settings: Option<SettingsSlot>,
}

impl ReactorApp {
    // Upstream panics when a key shown in this round is not declared at its end. This notice comes
    // after the window is gone, so a show in the same round is waiting and keeps the key.
    fn text_window_closed(&mut self, id: TextWindowId) {
        if window::releases_text_window(id) && self.texts.remove(&id).is_some() {
            debug!(
                event = "reactor_text_window_released",
                window = id.0,
                "[app::ReactorApp::text_window_closed] the closed text window's description is gone"
            );
        }
    }
}

impl Application for ReactorApp {
    type Input = Entry;
    type Message = Message;

    fn create(entry: &Entry, context: &ApplicationContext<Self>) -> Self {
        if let Err(e) = add_compact_sizes() {
            warn!(
                event = "reactor_compact_sizes_failed",
                error = %e,
                "[app::ReactorApp::create] the windows keep the standard control sizes"
            );
        }
        SLOT.with_borrow_mut(|slot| slot.sender = Some(context.sender()));
        if let Err(e) = arm(entry) {
            SLOT.with_borrow_mut(|slot| slot.create_failure = Some(e));
            context.exit();
        }
        Self {
            texts: BTreeMap::new(),
            settings: None,
        }
    }

    fn update(&mut self, message: Message, context: &ApplicationContext<Self>) {
        match message {
            Message::Exit => context.exit(),
            Message::ShowTextWindow(id, window) => {
                if !window::showable(&window) {
                    warn!(
                        event = "reactor_text_window_failed",
                        step = "empty",
                        window = id.0,
                        detail = "the description has no tabs",
                        "[app::ReactorApp::update] the text window was not shown"
                    );
                    return;
                }
                match window::ask_text_window(id) {
                    ShowLog::Raised => info!(
                        event = "reactor_text_window_raised",
                        window = id.0,
                        "[app::ReactorApp::update] the open text window is brought to the front"
                    ),
                    ShowLog::Requested => debug!(
                        event = "reactor_text_window_requested",
                        window = id.0,
                        "[app::ReactorApp::update] the text window is requested"
                    ),
                }
                if window::replaces(self.texts.get(&id).map(Rc::as_ref), &window) {
                    self.texts.insert(id, Rc::new(*window));
                }
                context.show_window(id.0);
            }
            Message::TextWindowClosed(id) => self.text_window_closed(id),
            Message::ShowSettings(window, request) => {
                if !window::has_pages(&window) {
                    warn!(
                        event = "reactor_settings_window_failed",
                        step = "empty",
                        detail = "the description has no pages",
                        "[app::ReactorApp::update] the settings window was not shown"
                    );
                    return;
                }
                match window::show_log(window::open_settings_hwnd().is_some()) {
                    ShowLog::Raised => info!(
                        event = "reactor_settings_window_raised",
                        "[app::ReactorApp::update] the open settings window is brought to the front"
                    ),
                    ShowLog::Requested => debug!(
                        event = "reactor_settings_window_requested",
                        "[app::ReactorApp::update] the settings window is requested"
                    ),
                }
                let page = window::next_page_call(self.settings.as_ref().map(|s| s.page), request);
                self.settings = Some(SettingsSlot {
                    window: Rc::new(*window),
                    page,
                });
                context.show_window(SETTINGS_KEY);
            }
            Message::RefreshSettings(window) => {
                if let Some(slot) = &mut self.settings {
                    slot.window = Rc::new(*window);
                }
            }
        }
    }

    fn view(&self, entry: &Entry, _: &ApplicationViewContext<Self>) -> ApplicationView {
        let view = ApplicationView::new().notify_icon(
            ICON_KEY,
            NotifyIcon::new(entry.icon_path.clone()).tooltip(entry.tooltip.clone()),
        );
        let view = self.texts.iter().fold(view, |view, (&id, text)| {
            view.window::<TextWindow>(
                id.0,
                TextWindowInput {
                    id,
                    text: Rc::clone(text),
                },
            )
        });
        match &self.settings {
            Some(slot) => view.window::<SettingsWindow>(
                SETTINGS_KEY,
                SettingsWindowInput {
                    window: Rc::clone(&slot.window),
                    page: slot.page,
                },
            ),
            None => view,
        }
    }
}

/// 小さい部品の寸法をアプリの資源の末尾に足す。後に足した辞書が先に引かれる。
fn add_compact_sizes() -> windows_core::Result<()> {
    let sizes = XamlReader::Load(COMPACT_SIZES)?.cast::<ResourceDictionary>()?;
    XamlApplication::Current()?
        .Resources()?
        .MergedDictionaries()?
        .Append(&sizes)
}

fn arm(entry: &Entry) -> windows_core::Result<()> {
    let queue = DispatcherQueue::GetForCurrentThread()?;
    if !queue.TryEnqueue(&DispatcherQueueHandler::new(entry.build_host))? {
        return Err(windows_core::Error::new(
            E_ILLEGAL_METHOD_CALL,
            "DispatcherQueue refused the host job",
        ));
    }
    let on_wake = entry.on_wake;
    let wake: Waker =
        Box::new(
            move || match queue.TryEnqueue(&DispatcherQueueHandler::new(on_wake)) {
                Ok(true) => {}
                Ok(false) => warn!("[app::wake] DispatcherQueue is shutting down"),
                Err(e) => error!(error = %e, "[app::wake] TryEnqueue failed"),
            },
        );
    if entry.waker.set(wake).is_err() {
        warn!("[app::ReactorApp] waker already set");
    }
    Ok(())
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
