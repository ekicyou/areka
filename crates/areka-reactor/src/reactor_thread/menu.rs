//! メニューの形の部品。

use std::cell::RefCell;
use std::marker::PhantomData;
use std::ptr::null_mut;
use std::time::Instant;

use tracing::{debug, error, warn};
use windows_core::{EventRevoker, Interface};

use super::host::XamlHost;
use super::window;
use crate::api::{ItemId, MenuDescription, MenuEntry, MenuLabel, ScreenPoint};
use crate::bindings::{
    EnumThreadWindows, FlyoutPlacementMode, FrameworkElement, GetCurrentThreadId,
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, HWND, HWND_TOPMOST, IControl,
    IFlyoutBase, IMenuFlyoutItem, IUIElement, IsWindow, IsWindowVisible, LPARAM, MenuFlyout,
    MenuFlyoutItem, MenuFlyoutItemBase, MenuFlyoutSeparator, MenuFlyoutSubItem, RECT,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
    ToggleMenuFlyoutItem,
};
use crate::bridge::{PartEnd, Ticket};

/// 部品の終わりを主スレッドへ知らせる口。イベントの受け手から呼ぶので何も抱えない関数に限る。
pub(super) type Report = fn(Ticket, PartEnd);

thread_local! {
    static PARTS: RefCell<Parts> = RefCell::new(Parts::default());
}

#[derive(Default)]
struct Parts {
    verdict: Verdict,
    shown: Option<Shown>,
    report: Option<Report>,
    held: ForegroundHold,
}

/// アイコンの右クリックで前面を取る前、または選んだ項目の動作の前に控えた、前面の窓。
#[derive(Debug, Default)]
struct ForegroundHold(Option<HWND>);

impl ForegroundHold {
    fn hold(&mut self, now: HWND, now_is_reactor_window: bool) {
        if !now_is_reactor_window {
            self.0 = Some(now);
        }
    }

    fn keep(&mut self, before: HWND) {
        if !before.is_null() {
            self.0 = Some(before);
        }
    }

    fn take_for_open(&mut self, now: HWND) -> HWND {
        self.0.take().unwrap_or(now)
    }

    fn release(&mut self) -> Option<HWND> {
        self.0.take()
    }
}

/// 今の前面の窓を控えてから、土台の窓を前面にする。前面が reactor のスレッドの窓なら前の控えのまま。
pub(super) fn hold_foreground(host: HWND) {
    let now = foreground_now();
    PARTS.with_borrow_mut(|parts| parts.held.hold(now, is_reactor_window(now)));
    take_foreground(host, None);
}

/// メニューを開かずに終わったとき、または選んだ項目の動作の後に、控えた前面の窓へ戻す。控えが無ければ何もしない。
pub(super) fn release_foreground() {
    let Some(before) = PARTS.with_borrow_mut(|parts| parts.held.release()) else {
        return;
    };
    let restored = restore_foreground(before);
    debug!(
        foreground_restored = restored,
        "[menu::release_foreground] held foreground released"
    );
}

/// 窓を開く・前へ出す頼みの前に、控えた前面を戻さずに捨てる。前面は reactor のスレッドに残り、窓が取る。
pub(super) fn yield_foreground_to_window() {
    if let Some(before) = PARTS.with_borrow_mut(|parts| parts.held.release()) {
        debug!(
            ?before,
            "[menu::yield_foreground_to_window] held foreground left to the window"
        );
    }
}

/// 出した部品の WinUI3 の物と、記録に要る開く前の様子。
struct Shown {
    ticket: Ticket,
    flyout: IFlyoutBase,
    _revokers: Vec<EventRevoker>,
    at: ScreenPoint,
    started: Instant,
    foreground: HWND,
    host: HWND,
}

/// 開いている部品の結果を 1 回だけ決める控え。
#[derive(Debug, Default)]
struct Verdict {
    open: Option<(Ticket, Option<ItemId>)>,
}

impl Verdict {
    fn begin(&mut self, ticket: Ticket) {
        self.open = Some((ticket, None));
    }

    /// まだ結果の決まっていない部品を、結果を決めずに外す。
    fn retire(&mut self) -> Option<Ticket> {
        self.open.take().map(|(ticket, _)| ticket)
    }

    fn pick(&mut self, ticket: Ticket, id: ItemId) {
        if let Some((open, picked)) = &mut self.open
            && *open == ticket
        {
            *picked = Some(id);
        }
    }

    fn is_open(&self, ticket: Ticket) -> bool {
        self.open.is_some_and(|(open, _)| open == ticket)
    }

    fn closed(&mut self, ticket: Ticket) -> Option<PartEnd> {
        let (_, picked) = self.open.take_if(|(open, _)| *open == ticket)?;
        Some(picked.map_or(PartEnd::Dismissed, PartEnd::Selected))
    }

    fn abandon(&mut self, ticket: Ticket) -> bool {
        self.open.take_if(|(open, _)| *open == ticket).is_some()
    }
}

/// メニューの形の部品。reactor のスレッドに 1 つだけ置き、土台の窓より先に落とす。
pub(super) struct MenuPart {
    _thread: PhantomData<*const ()>,
}

impl MenuPart {
    pub(super) fn new(report: Report) -> Self {
        PARTS.with_borrow_mut(|parts| parts.report = Some(report));
        Self {
            _thread: PhantomData,
        }
    }

    /// 記述からメニューを組み、`at` を基準に出す。結果は閉じたときに 1 回だけ知らせる。
    pub(super) fn open(
        &self,
        host: &XamlHost,
        ticket: Ticket,
        at: ScreenPoint,
        menu: &MenuDescription,
    ) {
        if has_no_entries(menu) {
            release_foreground();
            fail(ticket, "open", "the menu has no items".to_string());
            return;
        }
        retire_shown();

        let started = Instant::now();
        let (flyout, revokers) = match build(host, ticket, at, menu) {
            Ok(built) => built,
            Err(detail) => {
                release_foreground();
                fail(ticket, "open", detail);
                return;
            }
        };
        let foreground = PARTS.with_borrow_mut(|parts| parts.held.take_for_open(foreground_now()));
        take_foreground(host.hwnd(), Some(ticket));
        PARTS.with_borrow_mut(|parts| {
            parts.verdict.begin(ticket);
            parts.shown = Some(Shown {
                ticket,
                flyout: flyout.clone(),
                _revokers: revokers,
                at,
                started,
                foreground,
                host: host.hwnd(),
            });
        });
        // No borrow of PARTS may be held here: ShowAt can raise Opened and Closed synchronously.
        let shown = host
            .anchor()
            .cast::<FrameworkElement>()
            .and_then(|anchor| flyout.ShowAt(&anchor));
        if let Err(e) = shown
            && PARTS.with_borrow_mut(|parts| parts.verdict.abandon(ticket))
        {
            restore_foreground(foreground);
            fail(ticket, "open", format!("ShowAt: {e}"));
        }
    }

    /// 開いている部品を隠す。結果は閉じたときの道で決まる。
    pub(super) fn close(&self, ticket: Ticket) {
        let shown = PARTS.with_borrow(|parts| {
            parts
                .shown
                .as_ref()
                .filter(|_| parts.verdict.is_open(ticket))
                .map(|shown| (shown.flyout.clone(), shown.foreground))
        });
        if let Some((flyout, foreground)) = shown
            && let Err(e) = flyout.Hide()
            && PARTS.with_borrow_mut(|parts| parts.verdict.abandon(ticket))
        {
            restore_foreground(foreground);
            fail(ticket, "close", format!("Hide: {e}"));
        }
    }
}

impl Drop for MenuPart {
    fn drop(&mut self) {
        let shown = PARTS.with_borrow_mut(|parts| {
            parts.report = None;
            parts.verdict.retire();
            parts.shown.take()
        });
        if let Some(shown) = shown
            && let Err(e) = shown.flyout.Hide()
        {
            warn!(error = %e, "[menu::MenuPart] Hide on teardown failed");
        }
    }
}

fn has_no_entries(menu: &MenuDescription) -> bool {
    menu.entries.is_empty()
}

/// 前の部品を片付ける。結果の決まっていない部品は「何も選ばれなかった」で確定し、隠した後に知らせる。
fn retire_shown() {
    let (retired, shown) =
        PARTS.with_borrow_mut(|parts| (parts.verdict.retire(), parts.shown.take()));
    let Some(shown) = shown else { return };
    // Hide even a decided menu: a failed Hide on close may have left it on screen.
    if let Err(e) = shown.flyout.Hide() {
        warn!(ticket = shown.ticket, error = %e, "[menu::retire_shown] Hide of the replaced menu failed");
    }
    if let Some(ticket) = retired {
        finish(ticket, PartEnd::Dismissed, shown.foreground);
    }
}

fn call(name: &'static str) -> impl Fn(windows_core::Error) -> String {
    move |e| format!("{name}: {e}")
}

fn build(
    host: &XamlHost,
    ticket: Ticket,
    at: ScreenPoint,
    menu: &MenuDescription,
) -> Result<(IFlyoutBase, Vec<EventRevoker>), String> {
    host.move_to(at).map_err(call("SetWindowPos"))?;
    host.set_popup_bounds(menu.bounds)
        .map_err(call("SetShouldConstrainPopupsToWorkArea"))?;
    host.apply_app_theme();
    let flyout = MenuFlyout::new().map_err(call("MenuFlyout::new"))?;
    let base = flyout
        .cast::<IFlyoutBase>()
        .map_err(call("cast IFlyoutBase"))?;
    base.SetPlacement(FlyoutPlacementMode::BottomEdgeAlignedLeft)
        .map_err(call("SetPlacement"))?;
    base.SetShouldConstrainToRootBounds(false)
        .map_err(call("SetShouldConstrainToRootBounds"))?;
    let root = host
        .anchor()
        .cast::<IUIElement>()
        .and_then(|anchor| anchor.XamlRoot())
        .map_err(call("XamlRoot"))?;
    base.SetXamlRoot(&root).map_err(call("SetXamlRoot"))?;

    let items = flyout.Items().map_err(call("Items"))?;
    let mut revokers = Vec::new();
    append_entries(&items, &menu.entries, ticket, &mut revokers)?;
    revokers.push(
        base.Opened(move |_, _| on_opened(ticket))
            .map_err(call("add Opened"))?,
    );
    revokers.push(
        base.Closed(move |_, _| on_closed(ticket))
            .map_err(call("add Closed"))?,
    );
    Ok((base, revokers))
}

fn append_entries(
    items: &windows_collections::IVector<MenuFlyoutItemBase>,
    entries: &[MenuEntry],
    ticket: Ticket,
    revokers: &mut Vec<EventRevoker>,
) -> Result<(), String> {
    for entry in entries {
        let element = match entry {
            MenuEntry::Item(item) => {
                let element: IMenuFlyoutItem = if item.checked {
                    let toggle =
                        ToggleMenuFlyoutItem::new().map_err(call("ToggleMenuFlyoutItem::new"))?;
                    toggle.SetIsChecked(true).map_err(call("SetIsChecked"))?;
                    toggle.cast().map_err(call("cast IMenuFlyoutItem"))?
                } else {
                    MenuFlyoutItem::new()
                        .map_err(call("MenuFlyoutItem::new"))?
                        .cast()
                        .map_err(call("cast IMenuFlyoutItem"))?
                };
                element.SetText(&item.label.text).map_err(call("SetText"))?;
                let id = item.id;
                revokers.push(
                    element
                        .Click(move |_, _| on_click(ticket, id))
                        .map_err(call("add Click"))?,
                );
                let element = element
                    .cast::<MenuFlyoutItemBase>()
                    .map_err(call("cast MenuFlyoutItemBase"))?;
                enabled_and_access_key(&element, &item.label, item.enabled)?;
                element
            }
            MenuEntry::Submenu(submenu) => {
                let element = MenuFlyoutSubItem::new().map_err(call("MenuFlyoutSubItem::new"))?;
                element
                    .SetText(&submenu.label.text)
                    .map_err(call("SetText"))?;
                let children = element.Items().map_err(call("Items"))?;
                append_entries(&children, &submenu.entries, ticket, revokers)?;
                let element = element
                    .cast::<MenuFlyoutItemBase>()
                    .map_err(call("cast MenuFlyoutItemBase"))?;
                enabled_and_access_key(&element, &submenu.label, submenu.enabled)?;
                element
            }
            MenuEntry::Separator => MenuFlyoutSeparator::new()
                .map_err(call("MenuFlyoutSeparator::new"))?
                .cast::<MenuFlyoutItemBase>()
                .map_err(call("cast MenuFlyoutItemBase"))?,
        };
        items.Append(&element).map_err(call("Items.Append"))?;
    }
    Ok(())
}

fn enabled_and_access_key(
    element: &MenuFlyoutItemBase,
    label: &MenuLabel,
    enabled: bool,
) -> Result<(), String> {
    element
        .cast::<IControl>()
        .and_then(|control| control.SetIsEnabled(enabled))
        .map_err(call("SetIsEnabled"))?;
    if let Some(key) = access_key_text(label.access_key) {
        element
            .cast::<IUIElement>()
            .and_then(|element| element.SetAccessKey(&key))
            .map_err(call("SetAccessKey"))?;
    }
    Ok(())
}

fn on_click(ticket: Ticket, id: ItemId) {
    PARTS.with_borrow_mut(|parts| parts.verdict.pick(ticket, id));
}

fn on_opened(ticket: Ticket) {
    let Some((at, started, host)) = PARTS.with_borrow(|parts| {
        parts
            .shown
            .as_ref()
            .filter(|shown| shown.ticket == ticket)
            .map(|shown| (shown.at, shown.started, shown.host))
    }) else {
        return;
    };
    let open_ms = started.elapsed().as_millis() as u64;
    let windows = thread_popups(host);
    raise_topmost(&windows);
    let rects: Vec<RECT> = windows.iter().map(|(_, rect)| *rect).collect();
    let rect = largest(&rects).map(|r| [r.left, r.top, r.right, r.bottom]);
    debug!(
        event = "reactor_part_opened",
        ticket,
        x = at.x,
        y = at.y,
        rect = ?rect,
        windows = windows.len(),
        open_ms,
        foreground_taken = foreground_now() == host,
        "[menu::on_opened] menu opened"
    );
    super::report_opened(ticket);
}

fn on_closed(ticket: Ticket) {
    // The closed menu stays in `shown` until the next open: dropping its revokers here would
    // revoke the handler that is running.
    let decided = PARTS.with_borrow_mut(|parts| {
        let end = parts.verdict.closed(ticket)?;
        let foreground = parts
            .shown
            .as_ref()
            .map_or(null_mut(), |shown| shown.foreground);
        Some((end, foreground))
    });
    if let Some((end, foreground)) = decided {
        finish(ticket, end, foreground);
    }
}

fn finish(ticket: Ticket, end: PartEnd, before: HWND) {
    let restored = if restores_on_close(&end) {
        restore_foreground(before)
    } else {
        PARTS.with_borrow_mut(|parts| parts.held.keep(before));
        "held_for_action"
    };
    debug!(
        event = "reactor_part_closed",
        ticket,
        outcome = ?end,
        foreground_restored = restored,
        "[menu::finish] menu closed"
    );
    report(ticket, end);
}

fn fail(ticket: Ticket, job: &'static str, detail: String) {
    error!(
        event = "reactor_job_failed",
        ticket,
        job,
        detail = %detail,
        "[menu::fail] menu job failed"
    );
    report(ticket, PartEnd::Failed { detail });
}

fn report(ticket: Ticket, end: PartEnd) {
    if let Some(report) = PARTS.with_borrow(|parts| parts.report) {
        report(ticket, end);
    }
}

fn foreground_now() -> HWND {
    // SAFETY: GetForegroundWindow takes no arguments and only reads the current foreground.
    unsafe { GetForegroundWindow() }
}

fn take_foreground(host: HWND, ticket: Option<Ticket>) {
    // SAFETY: `host` is the live host window owned by this thread.
    if !unsafe { SetForegroundWindow(host) }.as_bool() {
        debug!(
            ?ticket,
            "[menu::take_foreground] SetForegroundWindow on the host was refused"
        );
    }
}

fn is_reactor_window(hwnd: HWND) -> bool {
    let on_reactor_thread = hwnd.is_null()
        // SAFETY: GetWindowThreadProcessId accepts any handle; a null out-pointer skips the process id.
        || unsafe { GetWindowThreadProcessId(hwnd, null_mut()) == GetCurrentThreadId() };
    counts_as_reactor_window(on_reactor_thread, hwnd, &window::open_hwnds())
}

/// 前面の控えと戻しで、reactor のスレッドの窓として扱うか。開いている文章の窓と設定の窓は他のアプリの窓と同じに扱う。
fn counts_as_reactor_window(on_reactor_thread: bool, hwnd: HWND, texts: &[HWND]) -> bool {
    on_reactor_thread && !texts.contains(&hwnd)
}

/// このスレッドの窓のうち、メニューの窓として数えるか。土台の窓と開いている文章の窓・設定の窓は数えない。
fn is_menu_window(hwnd: HWND, host: HWND, texts: &[HWND]) -> bool {
    hwnd != host && !texts.contains(&hwnd)
}

/// 閉じた後、前面が reactor のスレッドの窓に残っていれば開く前の窓へ戻す。戻したかを語で返す。
fn restore_foreground(before: HWND) -> &'static str {
    // SAFETY: IsWindow accepts any handle value and only checks whether it names a window.
    let before_alive = !before.is_null() && unsafe { IsWindow(before) }.as_bool();
    if let Err(reason) = restore_wanted(before_alive, is_reactor_window(foreground_now())) {
        return reason;
    }
    // SAFETY: `before` named a live window just above; if it is gone by now the call only fails.
    if unsafe { SetForegroundWindow(before) }.as_bool() {
        "restored"
    } else {
        "refused"
    }
}

/// メニューの窓を常に手前の帯の一番手前へ当て直す。断られても開いたままにして記録だけ残す。
fn raise_topmost(windows: &[(HWND, RECT)]) {
    for (hwnd, _) in windows {
        // SAFETY: `hwnd` came from EnumThreadWindows on this thread just now; a window gone since
        // only makes the call fail.
        let raised = unsafe {
            SetWindowPos(
                *hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32,
            )
        };
        if !raised.as_bool() {
            warn!(error = %windows_core::Error::from_thread(), "[menu::raise_topmost] SetWindowPos refused");
        }
    }
}

/// このスレッドの見えている最上位の窓のうち、土台の窓と文章の窓でない物とその矩形。
fn thread_popups(host: HWND) -> Vec<(HWND, RECT)> {
    struct Collect {
        host: HWND,
        texts: Vec<HWND>,
        rects: Vec<(HWND, RECT)>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_core::BOOL {
        // SAFETY: `lparam` is the `Collect` borrowed by `thread_popups` for the whole enumeration.
        let collect = unsafe { &mut *(lparam as *mut Collect) };
        if !is_menu_window(hwnd, collect.host, &collect.texts) {
            return true.into();
        }
        // SAFETY: `hwnd` is a live window handed over by EnumThreadWindows.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return true.into();
        }
        let mut rect = RECT::default();
        // SAFETY: same live window; `rect` is a local out-parameter.
        if unsafe { GetWindowRect(hwnd, &mut rect) }.as_bool() {
            collect.rects.push((hwnd, rect));
        }
        true.into()
    }
    let mut collect = Collect {
        host,
        texts: window::open_hwnds(),
        rects: Vec::new(),
    };
    // SAFETY: `visit` only touches `collect` through `lparam`, which outlives this synchronous
    // call; the thread id is the calling thread's own.
    let _ = unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(visit),
            &mut collect as *mut Collect as LPARAM,
        )
    };
    collect.rects
}

/// 閉じたその場で前面を戻すか。選ばれたときは、動作が文章の窓を開けば前面をその窓へ渡すため、主スレッドが動作の後に戻す。
fn restores_on_close(end: &PartEnd) -> bool {
    !matches!(end, PartEnd::Selected(_))
}

/// 閉じた後に前面を戻すか。戻さないなら理由の語を返す。
fn restore_wanted(before_alive: bool, now_is_reactor_window: bool) -> Result<(), &'static str> {
    if !before_alive {
        return Err("no_window_before");
    }
    if !now_is_reactor_window {
        return Err("not_reactor_window");
    }
    Ok(())
}

fn access_key_text(key: Option<char>) -> Option<String> {
    key.map(String::from)
}

fn largest(rects: &[RECT]) -> Option<RECT> {
    let area = |r: &RECT| i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
    rects.iter().copied().max_by_key(area)
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
