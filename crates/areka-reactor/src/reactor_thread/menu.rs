//! メニューの形の部品。

use std::cell::RefCell;
use std::marker::PhantomData;
use std::ptr::null_mut;
use std::time::Instant;

use tracing::{debug, error, warn};
use windows_core::{EventRevoker, Interface};

use super::host::XamlHost;
use crate::api::{ItemId, MenuDescription, MenuEntry, ScreenPoint};
use crate::bindings::{
    EnumThreadWindows, FlyoutPlacementMode, FrameworkElement, GetCurrentThreadId,
    GetForegroundWindow, GetWindowRect, HWND, IFlyoutBase, IUIElement, IsWindowVisible, LPARAM,
    MenuFlyout, MenuFlyoutItem, MenuFlyoutItemBase, RECT,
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
            fail(ticket, "open", "the menu has no items".to_string());
            return;
        }
        retire_shown();

        // SAFETY: GetForegroundWindow takes no arguments and only reads the current foreground.
        let foreground = unsafe { GetForegroundWindow() };
        let started = Instant::now();
        let (flyout, revokers) = match build(host, ticket, at, menu) {
            Ok(built) => built,
            Err(detail) => {
                fail(ticket, "open", detail);
                return;
            }
        };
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
            fail(ticket, "open", format!("ShowAt: {e}"));
        }
    }

    /// 開いている部品を隠す。結果は閉じたときの道で決まる。
    pub(super) fn close(&self, ticket: Ticket) {
        let flyout = PARTS.with_borrow(|parts| {
            parts
                .shown
                .as_ref()
                .filter(|_| parts.verdict.is_open(ticket))
                .map(|shown| shown.flyout.clone())
        });
        if let Some(flyout) = flyout
            && let Err(e) = flyout.Hide()
            && PARTS.with_borrow_mut(|parts| parts.verdict.abandon(ticket))
        {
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

fn build(
    host: &XamlHost,
    ticket: Ticket,
    at: ScreenPoint,
    menu: &MenuDescription,
) -> Result<(IFlyoutBase, Vec<EventRevoker>), String> {
    let call = |name: &'static str| move |e: windows_core::Error| format!("{name}: {e}");
    host.move_to(at).map_err(call("SetWindowPos"))?;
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
    let mut revokers = Vec::with_capacity(menu.entries.len() + 2);
    for item in menu.entries.iter().filter_map(|entry| match entry {
        MenuEntry::Item(item) => Some(item),
        MenuEntry::Submenu(_) | MenuEntry::Separator => None,
    }) {
        let entry = MenuFlyoutItem::new().map_err(call("MenuFlyoutItem::new"))?;
        entry.SetText(&item.label.text).map_err(call("SetText"))?;
        let id = item.id;
        revokers.push(
            entry
                .Click(move |_, _| on_click(ticket, id))
                .map_err(call("add Click"))?,
        );
        let entry = entry
            .cast::<MenuFlyoutItemBase>()
            .map_err(call("cast MenuFlyoutItemBase"))?;
        items.Append(&entry).map_err(call("Items.Append"))?;
    }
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

fn on_click(ticket: Ticket, id: ItemId) {
    PARTS.with_borrow_mut(|parts| parts.verdict.pick(ticket, id));
}

fn on_opened(ticket: Ticket) {
    let Some((at, started, foreground, host)) = PARTS.with_borrow(|parts| {
        parts
            .shown
            .as_ref()
            .filter(|shown| shown.ticket == ticket)
            .map(|shown| (shown.at, shown.started, shown.foreground, shown.host))
    }) else {
        return;
    };
    let open_ms = started.elapsed().as_millis() as u64;
    let windows = thread_popups(host);
    let rect = largest(&windows).map(|r| [r.left, r.top, r.right, r.bottom]);
    debug!(
        event = "reactor_part_opened",
        ticket,
        x = at.x,
        y = at.y,
        rect = ?rect,
        windows = windows.len(),
        open_ms,
        foreground_kept = foreground_is(foreground),
        "[menu::on_opened] menu opened"
    );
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

fn finish(ticket: Ticket, end: PartEnd, foreground: HWND) {
    debug!(
        event = "reactor_part_closed",
        ticket,
        outcome = ?end,
        foreground_kept = foreground_is(foreground),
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

fn foreground_is(before: HWND) -> bool {
    // SAFETY: GetForegroundWindow takes no arguments and only reads the current foreground.
    let now = unsafe { GetForegroundWindow() };
    now == before
}

/// このスレッドの見えている最上位の窓のうち、土台の窓でない物の矩形。
fn thread_popups(host: HWND) -> Vec<RECT> {
    struct Collect {
        host: HWND,
        rects: Vec<RECT>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_core::BOOL {
        // SAFETY: `lparam` is the `Collect` borrowed by `thread_popups` for the whole enumeration.
        let collect = unsafe { &mut *(lparam as *mut Collect) };
        if hwnd == collect.host {
            return true.into();
        }
        // SAFETY: `hwnd` is a live window handed over by EnumThreadWindows.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return true.into();
        }
        let mut rect = RECT::default();
        // SAFETY: same live window; `rect` is a local out-parameter.
        if unsafe { GetWindowRect(hwnd, &mut rect) }.as_bool() {
            collect.rects.push(rect);
        }
        true.into()
    }
    let mut collect = Collect {
        host,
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

fn largest(rects: &[RECT]) -> Option<RECT> {
    let area = |r: &RECT| i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
    rects.iter().copied().max_by_key(area)
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
