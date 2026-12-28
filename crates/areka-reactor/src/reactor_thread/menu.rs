//! メニューの形の部品。

use std::cell::RefCell;
use std::marker::PhantomData;
use std::ptr::null_mut;
use std::time::Instant;

use tracing::{debug, error, warn};
use windows_core::{IInspectable, Interface};

use super::host::XamlHost;
use super::menu_picture::{MenuPictures, WaitingRow, call};
use super::menu_row;
use super::pointed::{self, PointedState, Registrations, Setter, Signal};
use super::tooltip;
use super::tray_picture::monitor_dpi;
use super::window;
use crate::api::{ItemId, MenuDescription, MenuEntry, PointedRow, ScreenPoint, ScreenRect};
use crate::bindings::{
    DWORD, EnumThreadWindows, FlyoutPlacementMode, FrameworkElement, GetCurrentThreadId,
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, HWND, HWND_TOPMOST, IFlyoutBase,
    IUIElement, IsWindow, IsWindowVisible, KillTimer, LPARAM, MONITOR_DEFAULTTONEAREST, MenuFlyout,
    MenuFlyoutItemBase, MonitorFromPoint, POINT, RECT, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetTimer, SetWindowPos, UINT, UINT_PTR,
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
    _registrations: Registrations,
    pointed: PointedState,
    /// 主スレッドへ最後に知らせた行。
    told: Option<PointedRow>,
    leave_timer: Option<LeaveTimer>,
    at: ScreenPoint,
    started: Instant,
    foreground: HWND,
    host: HWND,
}

impl Shown {
    /// 今の行をカーソルが決めている間だけ、外へ出ていないかを見に行く時計を動かす。
    fn keep_leave_timer(&mut self) {
        if self.pointed.leavable().is_none() {
            self.leave_timer = None;
        } else if self.leave_timer.is_none() {
            self.leave_timer = LeaveTimer::start(self.host);
        }
    }
}

const LEAVE_TIMER: UINT_PTR = 1;
const LEAVE_INTERVAL_MS: UINT = 100;

/// カーソルがメニューの外へ出たかを見に行く時計。落とすと止まる。
// WinUI sends no event when the pointer jumps out of the menu window, so nothing else can tell.
struct LeaveTimer(HWND);

impl LeaveTimer {
    fn start(host: HWND) -> Option<Self> {
        // SAFETY: `host` is the live host window of this thread, and `look_for_leaving` is a
        // static function of the callback's type.
        if unsafe { SetTimer(host, LEAVE_TIMER, LEAVE_INTERVAL_MS, Some(look_for_leaving)) } == 0 {
            warn!(
                error = %windows_core::Error::from_thread(),
                "[menu::LeaveTimer] SetTimer failed; a pointer that jumps out of the menu is not noticed"
            );
            return None;
        }
        Some(Self(host))
    }
}

impl Drop for LeaveTimer {
    fn drop(&mut self) {
        // SAFETY: KillTimer accepts any window handle and only fails when the timer is gone.
        if !unsafe { KillTimer(self.0, LEAVE_TIMER) }.as_bool() {
            debug!(
                error = %windows_core::Error::from_thread(),
                "[menu::LeaveTimer] KillTimer failed"
            );
        }
    }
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

/// 結果の決まっていないメニューが在るか。
pub(super) fn is_open() -> bool {
    PARTS.with_borrow(|parts| parts.verdict.open.is_some())
}

/// メニューの形の部品。reactor のスレッドに 1 つだけ置き、土台の窓より先に落とす。
pub(super) struct MenuPart {
    pictures: RefCell<MenuPictures>,
    _thread: PhantomData<*const ()>,
}

impl MenuPart {
    pub(super) fn new(report: Report, pictures: MenuPictures) -> Self {
        PARTS.with_borrow_mut(|parts| parts.report = Some(report));
        Self {
            pictures: RefCell::new(pictures),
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
        let mut waiting = Vec::new();
        let (flyout, registrations) = match build(host, ticket, at, menu, &mut waiting) {
            Ok(built) => built,
            Err(detail) => {
                release_foreground();
                fail(ticket, "open", detail);
                return;
            }
        };
        self.pictures
            .borrow_mut()
            .begin(waiting, side_for(dpi_at(at), at));
        let foreground = PARTS.with_borrow_mut(|parts| parts.held.take_for_open(foreground_now()));
        take_foreground(host.hwnd(), Some(ticket));
        PARTS.with_borrow_mut(|parts| {
            parts.verdict.begin(ticket);
            parts.shown = Some(Shown {
                ticket,
                flyout: flyout.clone(),
                _registrations: registrations,
                pointed: PointedState::default(),
                told: None,
                leave_timer: None,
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

    /// 届いた一覧の絵を、開いているメニューの行へ入れる。
    pub(super) fn deliver_pictures(&self) {
        self.pictures.borrow_mut().deliver();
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

fn dpi_at(at: ScreenPoint) -> Option<u32> {
    // SAFETY: MonitorFromPoint takes the point by value and always gives the nearest monitor.
    let monitor =
        unsafe { MonitorFromPoint(POINT { x: at.x, y: at.y }, MONITOR_DEFAULTTONEAREST as u32) };
    monitor_dpi(monitor)
}

/// 一覧の絵の一辺。拡大率を取れなければ、記録して 100% の大きさにする。
fn side_for(dpi: Option<u32>, at: ScreenPoint) -> u32 {
    menu_row::picture_side(dpi.unwrap_or_else(|| {
        warn!(
            event = "menu_picture_dpi_unknown",
            x = at.x,
            y = at.y,
            "[menu::side_for] list pictures are read at the 100% size"
        );
        96
    }))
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
    waiting: &mut Vec<WaitingRow>,
) -> Result<(IFlyoutBase, Registrations), String> {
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
    let mut registrations = Registrations::default();
    append_entries(
        &items,
        &menu.entries,
        ticket,
        &mut 0,
        &mut registrations,
        waiting,
    )?;
    registrations.events.push(
        base.Opened(move |_, _| on_opened(ticket))
            .map_err(call("add Opened"))?,
    );
    registrations.events.push(
        base.Closed(move |_, _| on_closed(ticket))
            .map_err(call("add Closed"))?,
    );
    Ok((base, registrations))
}

fn append_entries(
    items: &windows_collections::IVector<MenuFlyoutItemBase>,
    entries: &[MenuEntry],
    ticket: Ticket,
    next_row: &mut u32,
    registrations: &mut Registrations,
    waiting: &mut Vec<WaitingRow>,
) -> Result<(), String> {
    for entry in entries {
        let row = match entry {
            MenuEntry::Item(item) => {
                let id = item.id;
                let (row, click) = menu_row::item(item, move || on_click(ticket, id), waiting)?;
                registrations.events.push(click);
                watch_pointed(&row, ticket, next_row, Some(id), registrations);
                row
            }
            MenuEntry::Submenu(submenu) => {
                let (row, children) = menu_row::submenu(submenu, waiting)?;
                watch_pointed(&row, ticket, next_row, None, registrations);
                append_entries(
                    &children,
                    &submenu.entries,
                    ticket,
                    next_row,
                    registrations,
                    waiting,
                )?;
                row
            }
            MenuEntry::Separator => menu_row::separator()?,
        };
        items.Append(&row).map_err(call("Items.Append"))?;
    }
    Ok(())
}

/// 行に通し番号を振り、指されたことを伝えさせる。見出しの `item` は `None`。
fn watch_pointed(
    element: &MenuFlyoutItemBase,
    ticket: Ticket,
    next_row: &mut u32,
    item: Option<ItemId>,
    registrations: &mut Registrations,
) {
    let row = *next_row;
    *next_row += 1;
    pointed::watch(element, row, registrations, move |signal, sender| {
        on_pointed(ticket, row, item, signal, sender);
    });
}

fn on_pointed(
    ticket: Ticket,
    row: u32,
    item: Option<ItemId>,
    signal: Signal,
    sender: Option<&IInspectable>,
) {
    let cursor = pointed::cursor();
    let applied = PARTS.with_borrow_mut(|parts| {
        let open = parts.verdict.is_open(ticket);
        let shown = parts.shown.as_mut().filter(|_| open)?;
        let applied = shown.pointed.apply(signal, row, cursor);
        if applied.record {
            shown.keep_leave_timer();
        }
        Some((applied, shown.pointed.current(), shown.host))
    });
    let Some((applied, current, host)) = applied else {
        return;
    };
    if applied.record {
        debug!(
            event = "menu_pointed_signal",
            ticket,
            row,
            item = ?item,
            signal = %signal.name(),
            changed = applied.changed,
            focus_state = signal.focus_state().map(display),
            current = ?current.map(|(row, _)| row),
            by_key = current.is_some_and(|(_, setter)| setter == Setter::Key),
            cursor = ?cursor,
            "[menu::on_pointed] menu row event"
        );
    }
    if !applied.tell {
        return;
    }
    let item = item.filter(|_| current.is_some_and(|(current, _)| current == row));
    let told = pointed::told(
        item,
        || pointed::row_rect(sender, host),
        || open_stages(host),
    );
    let is_new = PARTS.with_borrow_mut(|parts| {
        let shown = parts.shown.as_mut()?;
        Some(std::mem::replace(&mut shown.told, told.clone()) != told)
    });
    if is_new == Some(true) {
        super::report_pointed(ticket, told);
    }
}

/// 開いている段の窓の矩形。
fn open_stages(host: HWND) -> Vec<ScreenRect> {
    let rects = thread_popups(host).into_iter().map(|(_, rect)| ScreenRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    });
    rects.collect()
}

/// カーソルが決めた行から、カーソルがメニューの外へ出ていれば、去ったことにする。
unsafe extern "system" fn look_for_leaving(_: HWND, _: UINT, _: UINT_PTR, _: DWORD) {
    let watched = PARTS.with_borrow_mut(|parts| {
        let shown = parts.shown.as_mut()?;
        let row = shown
            .pointed
            .leavable()
            .filter(|_| parts.verdict.is_open(shown.ticket));
        if row.is_none() {
            shown.leave_timer = None;
        }
        let item = shown.told.as_ref().map(|told| told.id);
        Some((shown.ticket, row?, item, shown.host))
    });
    if let Some((ticket, row, item, host)) = watched
        && let Some(cursor) = pointed::cursor()
        && pointed::is_outside(cursor, &open_stages(host))
    {
        on_pointed(ticket, row, item, Signal::PointerOutside, None);
    }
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
        if let Some(shown) = parts.shown.as_mut().filter(|shown| shown.ticket == ticket) {
            shown.leave_timer = None;
        }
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

/// このスレッドの窓のうち、メニューの窓として数えるか。土台の窓と `left_out` の窓は数えない。
fn is_menu_window(hwnd: HWND, host: HWND, left_out: &[HWND]) -> bool {
    hwnd != host && !left_out.contains(&hwnd)
}

/// 土台の窓のほかに、メニューの窓に数えない窓。文章の窓・設定の窓・ツールチップの窓。
fn left_out() -> Vec<HWND> {
    let mut left_out = window::open_hwnds();
    left_out.extend(tooltip::open_hwnds());
    left_out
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

/// このスレッドの見えている最上位の窓のうち、土台の窓と `left_out` の窓でない物とその矩形。
pub(super) fn thread_popups(host: HWND) -> Vec<(HWND, RECT)> {
    struct Collect {
        host: HWND,
        left_out: Vec<HWND>,
        rects: Vec<(HWND, RECT)>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_core::BOOL {
        // SAFETY: `lparam` is the `Collect` borrowed by `thread_popups` for the whole enumeration.
        let collect = unsafe { &mut *(lparam as *mut Collect) };
        if !is_menu_window(hwnd, collect.host, &collect.left_out) {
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
        left_out: left_out(),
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

fn largest(rects: &[RECT]) -> Option<RECT> {
    let area = |r: &RECT| i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
    rects.iter().copied().max_by_key(area)
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
