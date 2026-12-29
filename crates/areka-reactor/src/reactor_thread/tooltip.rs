//! ツールチップの部品。

use std::cell::RefCell;
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;

use tracing::{debug, error, warn};
use windows_core::Interface;

use super::host::XamlHost;
use super::menu::{Report, thread_popups};
use super::menu_picture::call;
use super::receiver::work_area_of;
use super::tooltip_place::{Placement, Side, place};
use super::tray_picture::monitor_dpi;
use crate::api::{PopupBounds, ScreenPoint, ScreenRect, TooltipDescription};
use crate::bindings::{
    Flyout, FlyoutPlacementMode, FlyoutShowMode, FrameworkElement, GWL_EXSTYLE, GetWindowLongPtrW,
    HWND, HWND_TOPMOST, IFlyout, IFlyoutBase, IFrameworkElement, ITextBlock, IUIElement,
    IsWindowVisible, MONITOR_DEFAULTTONEAREST, MonitorFromPoint, POINT, RECT, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, Size, Style,
    TextBlock, TextWrapping, Thickness, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, XamlReader,
};
use crate::bridge::{PartEnd, Ticket};

/// 文字の周りの余白。標準の `ToolTip` と同じ。
const PADDING: Thickness = Thickness {
    left: 9.0,
    top: 6.0,
    right: 9.0,
    bottom: 8.0,
};
const BORDER: f64 = 1.0;
const FONT_SIZE: f64 = 12.0;
/// 影の高さ。標準の `ToolTip` と同じで、`Flyout` の標準の影（32）より小さい。
const SHADOW: f64 = 16.0;

/// 枠を含む幅の上限。標準の `ToolTip` と同じ。
const MAX_WIDTH: f64 = 320.0;

const FRAME_WIDTH: f64 = PADDING.left + PADDING.right + 2.0 * BORDER;
const FRAME_HEIGHT: f64 = PADDING.top + PADDING.bottom + 2.0 * BORDER;

// WinUI keeps 4 between a flyout and its target, and the target is 1 high.
/// 土台の窓の位置と枠の間に WinUI が空ける高さ。
const GAP: f64 = 5.0;

// WinUI moves a flyout that crosses the work area by any fraction to another side of its target.
/// 画素への丸めで枠が育つ分の余り。
const ROUNDING: f64 = 2.0;

/// 出した部品への操作。種類ごとに中身が違う。
trait Widget {
    /// 画面から消す。まだ開いていなければ、開くのを取りやめる。
    fn hide(&self) -> windows_core::Result<()>;
}

impl Widget for IFlyoutBase {
    fn hide(&self) -> windows_core::Result<()> {
        self.Hide()
    }
}

/// まだ終わりを知らせていないツールチップ。取り出した所が 1 回だけ終わりを知らせる。
struct Shown {
    ticket: Ticket,
    widget: Rc<dyn Widget>,
    /// 出す前から見えていた窓。
    before: Vec<HWND>,
    host: HWND,
    at: ScreenPoint,
    /// 測った枠の大きさ（物理ピクセル）。
    size: (i32, i32),
    started: Instant,
}

struct Tip {
    shown: Option<Shown>,
    report: Option<Report>,
    /// 開いたツールチップの窓。閉じた知らせか、消して画面から無くなったのを見るまで控える。
    windows: Vec<(Ticket, HWND)>,
    /// `windows` のうち、ほかのスレッドへ知らせる 1 枚の置き場。
    published: &'static AtomicPtr<c_void>,
}

/// 出ているツールチップの窓。reactor のスレッドだけが書く。
static OPEN: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// 出ているツールチップの窓。何枚か在れば一番奥の 1 枚。どのスレッドからも待たずに読める。
pub fn tooltip_window() -> Option<*mut c_void> {
    let hwnd = OPEN.load(Ordering::SeqCst);
    (!hwnd.is_null()).then_some(hwnd)
}

impl Default for Tip {
    fn default() -> Self {
        Self {
            shown: None,
            report: None,
            windows: Vec::new(),
            // Tests run side by side and each thread has its own Tip.
            published: if cfg!(test) {
                Box::leak(Box::default())
            } else {
                &OPEN
            },
        }
    }
}

impl Tip {
    fn take(&mut self, ticket: Ticket) -> Option<Shown> {
        self.shown.take_if(|shown| shown.ticket == ticket)
    }

    fn note(&mut self, ticket: Ticket, windows: &[HWND]) {
        self.windows
            .extend(windows.iter().map(|&hwnd| (ticket, hwnd)));
        self.publish();
    }

    fn keep(&mut self, wanted: impl Fn(Ticket, HWND) -> bool) {
        self.windows.retain(|&(ticket, hwnd)| wanted(ticket, hwnd));
        self.publish();
    }

    /// いちばん新しいツールチップの、一番奥の窓を知らせる。
    fn publish(&self) {
        let newest = self.windows.last().map(|&(ticket, _)| ticket);
        // The windows of one tooltip are brought to the top in this order, so the first is the lowest.
        let lowest = (self.windows.iter()).find(|&&(ticket, _)| Some(ticket) == newest);
        let hwnd = lowest.map_or(null_mut(), |&(_, hwnd)| hwnd.cast());
        self.published.store(hwnd, Ordering::SeqCst);
    }
}

thread_local! {
    static TIP: RefCell<Tip> = RefCell::new(Tip::default());
}

/// ツールチップの窓。消した後も、閉じた知らせが来るまで画面に残る物を含む。
pub(super) fn open_hwnds() -> Vec<HWND> {
    TIP.with_borrow(|tip| tip.windows.iter().map(|&(_, hwnd)| hwnd).collect())
}

/// ツールチップの部品。reactor のスレッドに 1 つだけ置き、土台の窓より先に落とす。
pub(super) struct TooltipPart {
    _thread: PhantomData<*const ()>,
}

impl TooltipPart {
    pub(super) fn new(report: Report) -> Self {
        TIP.with_borrow_mut(|tip| tip.report = Some(report));
        Self {
            _thread: PhantomData,
        }
    }

    /// `at` のそばに、避ける範囲と重ならないように出す。前に出したものは先に片付ける。
    pub(super) fn open(
        &self,
        host: &XamlHost,
        ticket: Ticket,
        at: ScreenPoint,
        tip: &TooltipDescription,
    ) {
        self.retire();
        if let Err(detail) = show(host, ticket, at, tip) {
            fail(ticket, "open", detail);
        }
    }

    /// 番号の合うツールチップを消す。
    pub(super) fn close(&self, ticket: Ticket) {
        if let Some(shown) = TIP.with_borrow_mut(|tip| tip.take(ticket)) {
            dismiss(shown);
        }
    }

    /// 番号によらず、出ているツールチップを消す。
    pub(super) fn retire(&self) {
        if let Some(shown) = TIP.with_borrow_mut(|tip| tip.shown.take()) {
            dismiss(shown);
        }
    }
}

impl Drop for TooltipPart {
    fn drop(&mut self) {
        let shown = TIP.with_borrow_mut(|tip| {
            tip.report = None;
            tip.shown.take()
        });
        if let Some(shown) = shown
            && let Err(e) = shown.widget.hide()
        {
            warn!(error = %e, "[tooltip::TooltipPart] Hide on teardown failed");
        }
        // Not before Hide: the tooltip is still on the screen until then.
        TIP.with_borrow_mut(|tip| tip.keep(|_, _| false));
    }
}

// The system may give the handle of a closed window to the next part before Closed arrives.
/// 消して、その場で画面から無くなった窓を控えから外す。
fn hide(widget: &dyn Widget) -> windows_core::Result<()> {
    let hidden = widget.hide();
    if hidden.is_ok() {
        TIP.with_borrow_mut(|tip| tip.keep(|_, hwnd| is_on_screen(hwnd)));
    }
    hidden
}

fn is_on_screen(hwnd: HWND) -> bool {
    // SAFETY: IsWindowVisible accepts any handle and gives false when the window is gone.
    unsafe { IsWindowVisible(hwnd) }.as_bool()
}

// Answered here and not in on_closed: a flyout hidden before it opened raises no Closed.
fn dismiss(shown: Shown) {
    match hide(&*shown.widget) {
        Ok(()) => finish(shown.ticket),
        Err(e) => fail(shown.ticket, "close", format!("Hide: {e}")),
    }
}

fn show(
    host: &XamlHost,
    ticket: Ticket,
    at: ScreenPoint,
    tip: &TooltipDescription,
) -> Result<(), String> {
    const NO_ROOM: &str = "the work area has no room for the tooltip";
    let started = Instant::now();
    let (work, scale) = screen_at(at)?;
    let text = text_block(&tip.text, text_width_limit(work.right - work.left, scale))
        .map_err(call("TextBlock"))?;
    let mut measured = measure(&text).map_err(call("Measure"))?;
    let placement = place(at, tip.avoid, needed_size(measured, scale), work).ok_or(NO_ROOM)?;
    let height = text_height_limit(placement.max_height, scale).ok_or(NO_ROOM)?;
    text.cast::<IFrameworkElement>()
        .and_then(|text| text.SetMaxHeight(height))
        .map_err(call("SetMaxHeight"))?;
    if measured.1 > height {
        measured = keep_whole_lines(&text, height).map_err(call("SetMaxLines"))?;
    }

    let flyout = build(host, ticket, &text, placement)?;
    // Read before TIP is borrowed: thread_popups asks TIP for the tooltip windows.
    let before = windows_on_screen(host.hwnd());
    TIP.with_borrow_mut(|state| {
        state.shown = Some(Shown {
            ticket,
            widget: Rc::new(flyout.clone()),
            before,
            host: host.hwnd(),
            at,
            size: frame_size((measured.0, measured.1.min(height)), scale),
            started,
        });
    });
    // No borrow of TIP may be held here: ShowAt raises Opening synchronously.
    let shown = host
        .anchor()
        .cast::<FrameworkElement>()
        .and_then(|anchor| flyout.ShowAt(&anchor));
    match shown {
        Err(e) if TIP.with_borrow_mut(|tip| tip.take(ticket)).is_some() => {
            Err(format!("ShowAt: {e}"))
        }
        _ => Ok(()),
    }
}

/// 点の在る画面の作業域と拡大率。
fn screen_at(at: ScreenPoint) -> Result<(ScreenRect, f64), String> {
    // SAFETY: MonitorFromPoint takes the point by value and always gives the nearest monitor.
    let monitor =
        unsafe { MonitorFromPoint(POINT { x: at.x, y: at.y }, MONITOR_DEFAULTTONEAREST as u32) };
    let work = work_area_of(monitor).ok_or("GetMonitorInfoW failed")?;
    let dpi = monitor_dpi(monitor).ok_or("GetDpiForMonitor failed")?;
    let work = ScreenRect {
        left: work.left,
        top: work.top,
        right: work.right,
        bottom: work.bottom,
    };
    Ok((work, f64::from(dpi) / 96.0))
}

fn text_block(text: &str, max_width: f64) -> windows_core::Result<TextBlock> {
    let block = TextBlock::new()?;
    let element = block.cast::<ITextBlock>()?;
    element.SetFontSize(FONT_SIZE)?;
    element.SetTextWrapping(TextWrapping::Wrap)?;
    element.SetText(text)?;
    block.cast::<IFrameworkElement>()?.SetMaxWidth(max_width)?;
    Ok(block)
}

fn measure(text: &TextBlock) -> windows_core::Result<(f64, f64)> {
    let element = text.cast::<IUIElement>()?;
    element.Measure(Size {
        width: f32::INFINITY,
        height: f32::INFINITY,
    })?;
    let size = element.DesiredSize()?;
    Ok((f64::from(size.width), f64::from(size.height)))
}

/// 高さに収まる行だけを残し、その大きさを返す。1 行も収まらなければ、1 行を途中で切る。
fn keep_whole_lines(text: &TextBlock, height: f64) -> windows_core::Result<(f64, f64)> {
    let element = text.cast::<ITextBlock>()?;
    let size_of = |lines| {
        element.SetMaxLines(lines)?;
        measure(text)
    };
    let lines = lines_within(height, |lines| Ok(size_of(lines)?.1))?;
    size_of(lines)
}

/// 高さに収まる行の数。`height_of` は、その行数までの文字の高さ。
fn lines_within(
    height: f64,
    mut height_of: impl FnMut(i32) -> windows_core::Result<f64>,
) -> windows_core::Result<i32> {
    // A line is never lower than its letters.
    let (mut fits, mut over) = (1, (height / FONT_SIZE) as i32 + 1);
    while over - fits > 1 {
        let lines = (fits + over) / 2;
        if height_of(lines)? <= height {
            fits = lines;
        } else {
            over = lines;
        }
    }
    Ok(fits)
}

/// 文字の幅の上限（DIP）。
fn text_width_limit(work_width: i32, scale: f64) -> f64 {
    let room = f64::from(work_width) / scale - ROUNDING;
    (room.min(MAX_WIDTH) - FRAME_WIDTH).max(0.0)
}

/// 文字の大きさ（DIP）から、置くのに要る大きさ（物理ピクセル）。
fn needed_size((width, height): (f64, f64), scale: f64) -> (i32, i32) {
    frame_size((width + ROUNDING, height + GAP + ROUNDING), scale)
}

/// 文字の大きさ（DIP）から、枠の大きさ（物理ピクセル）。
fn frame_size((width, height): (f64, f64), scale: f64) -> (i32, i32) {
    let pixels = |logical: f64| (logical * scale).ceil() as i32;
    (pixels(width + FRAME_WIDTH), pixels(height + FRAME_HEIGHT))
}

/// 選んだ側の空き（物理ピクセル）に収まる文字の高さ（DIP）。枠も入らなければ `None`。
fn text_height_limit(max_height: i32, scale: f64) -> Option<f64> {
    let room = f64::from(max_height) / scale - FRAME_HEIGHT - GAP - ROUNDING;
    (room > 0.0).then_some(room)
}

fn build(
    host: &XamlHost,
    ticket: Ticket,
    text: &TextBlock,
    placement: Placement,
) -> Result<IFlyoutBase, String> {
    host.move_to(ScreenPoint {
        x: placement.left,
        y: placement.edge_y,
    })
    .map_err(call("SetWindowPos"))?;
    host.set_popup_bounds(PopupBounds::WorkArea)
        .map_err(call("SetShouldConstrainPopupsToWorkArea"))?;
    host.apply_app_theme();

    let flyout = Flyout::new().map_err(call("Flyout::new"))?;
    let content = flyout.cast::<IFlyout>().map_err(call("cast IFlyout"))?;
    content.SetContent(text).map_err(call("SetContent"))?;
    let frame = frame_style().map_err(call("frame_style"))?;
    content
        .SetFlyoutPresenterStyle(&frame)
        .map_err(call("SetFlyoutPresenterStyle"))?;

    let base = flyout
        .cast::<IFlyoutBase>()
        .map_err(call("cast IFlyoutBase"))?;
    base.SetPlacement(match placement.side {
        Side::Below => FlyoutPlacementMode::BottomEdgeAlignedLeft,
        Side::Above => FlyoutPlacementMode::TopEdgeAlignedLeft,
    })
    .map_err(call("SetPlacement"))?;
    base.SetShowMode(FlyoutShowMode::Transient)
        .map_err(call("SetShowMode"))?;
    base.SetAreOpenCloseAnimationsEnabled(false)
        .map_err(call("SetAreOpenCloseAnimationsEnabled"))?;
    base.SetShouldConstrainToRootBounds(false)
        .map_err(call("SetShouldConstrainToRootBounds"))?;
    let root = host
        .anchor()
        .cast::<IUIElement>()
        .and_then(|anchor| anchor.XamlRoot())
        .map_err(call("XamlRoot"))?;
    base.SetXamlRoot(&root).map_err(call("SetXamlRoot"))?;

    // The handlers live as long as the flyout: one shown while the previous part is still going
    // away opens later on its own, and on_opening must be there to stop it if it was closed.
    base.Opening(move |sender, _| {
        if let Some(flyout) = sender.as_ref().and_then(|s| s.cast::<IFlyoutBase>().ok()) {
            on_opening(ticket, &flyout);
        }
    })
    .map_err(call("add Opening"))?
    .into_token();
    base.Opened(move |sender, _| {
        let flyout = sender.as_ref().and_then(|s| s.cast::<IFlyoutBase>().ok());
        on_opened(ticket, flyout.as_ref().map(|f| f as &dyn Widget));
    })
    .map_err(call("add Opened"))?
    .into_token();
    base.Closed(move |_, _| on_closed(ticket))
        .map_err(call("add Closed"))?
        .into_token();
    Ok(base)
}

/// 標準の `ToolTip` と同じ余白・幅・角・影で、文字だけを載せる様式。
fn frame_style() -> windows_core::Result<Style> {
    let Thickness {
        left,
        top,
        right,
        bottom,
    } = PADDING;
    // The default maximum height would cut a text the work area has room for.
    XamlReader::Load(&format!(
        r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="FlyoutPresenter" BasedOn="{{StaticResource DefaultFlyoutPresenterStyle}}">
    <Setter Property="Padding" Value="{left},{top},{right},{bottom}"/>
    <Setter Property="BorderThickness" Value="{BORDER}"/>
    <Setter Property="CornerRadius" Value="4"/>
    <Setter Property="MinWidth" Value="0"/>
    <Setter Property="MinHeight" Value="0"/>
    <Setter Property="MaxWidth" Value="{MAX_WIDTH}"/>
    <Setter Property="MaxHeight" Value="100000"/>
    <Setter Property="IsDefaultShadowEnabled" Value="False"/>
    <Setter Property="Template">
        <Setter.Value>
            <ControlTemplate TargetType="FlyoutPresenter">
                <ContentPresenter Content="{{TemplateBinding Content}}" Background="{{TemplateBinding Background}}" BackgroundSizing="InnerBorderEdge" BorderBrush="{{TemplateBinding BorderBrush}}" BorderThickness="{{TemplateBinding BorderThickness}}" CornerRadius="{{TemplateBinding CornerRadius}}" Padding="{{TemplateBinding Padding}}" Translation="0,0,{SHADOW}">
                    <ContentPresenter.Shadow><ThemeShadow/></ContentPresenter.Shadow>
                </ContentPresenter>
            </ControlTemplate>
        </Setter.Value>
    </Setter>
</Style>"#
    ))?
    .cast()
}

fn on_opening(ticket: Ticket, widget: &dyn Widget) {
    let wanted = TIP.with_borrow(|tip| tip.shown.as_ref().is_some_and(|s| s.ticket == ticket));
    if !wanted {
        hide_unwanted(ticket, widget);
    }
}

fn hide_unwanted(ticket: Ticket, widget: &dyn Widget) {
    if let Err(e) = widget.hide() {
        warn!(ticket, error = %e, "[tooltip::hide_unwanted] Hide of a tooltip closed before it opened failed");
    }
}

/// `widget` は開いた部品。もう求められていなければ消す。
fn on_opened(ticket: Ticket, widget: Option<&dyn Widget>) {
    let Some((before, host, at, size, started)) = TIP.with_borrow_mut(|tip| {
        let shown = tip.shown.as_mut().filter(|s| s.ticket == ticket)?;
        let before = std::mem::take(&mut shown.before);
        Some((before, shown.host, shown.at, shown.size, shown.started))
    }) else {
        if let Some(widget) = widget {
            hide_unwanted(ticket, widget);
        }
        return;
    };
    let open_ms = started.elapsed().as_millis() as u64;
    // Before the windows are noted: thread_popups leaves out every noted window.
    let (windows, rects): (Vec<_>, Vec<_>) = appeared(thread_popups(host), &before)
        .into_iter()
        .map(|(hwnd, r)| (hwnd, [r.left, r.top, r.right, r.bottom]))
        .unzip();
    if let Err(detail) = bring_to_front(ticket, &windows) {
        if let Some(shown) = TIP.with_borrow_mut(|tip| tip.take(ticket)) {
            if let Err(e) = hide(&*shown.widget) {
                warn!(ticket, error = %e, "[tooltip::on_opened] Hide of the failed tooltip failed");
            }
            fail(ticket, "open", detail);
        }
        return;
    }
    debug!(
        event = "reactor_part_opened",
        ticket,
        x = at.x,
        y = at.y,
        rects = ?rects,
        measured = ?size,
        open_ms,
        topmost = windows.iter().all(|&hwnd| ex_style(hwnd) & WS_EX_TOPMOST as isize != 0),
        "[tooltip::on_opened] tooltip opened"
    );
    super::report_opened(ticket);
}

fn on_closed(ticket: Ticket) {
    let shown = TIP.with_borrow_mut(|tip| {
        tip.keep(|opened, _| opened != ticket);
        tip.take(ticket)
    });
    if shown.is_some() {
        finish(ticket);
    }
}

fn windows_on_screen(host: HWND) -> Vec<HWND> {
    thread_popups(host)
        .into_iter()
        .map(|(hwnd, _)| hwnd)
        .collect()
}

/// 出す前には見えていなかった窓。
fn appeared(mut now: Vec<(HWND, RECT)>, before: &[HWND]) -> Vec<(HWND, RECT)> {
    now.retain(|(hwnd, _)| !before.contains(hwnd));
    now
}

/// 窓を控えてから、マウスを通す印を付けて一番手前へ置く。
fn bring_to_front(ticket: Ticket, windows: &[HWND]) -> Result<(), String> {
    // Noted first: a raise on another thread that finished before is overtaken by HWND_TOPMOST, and
    // one that reads after the note stays below. One that read before the note and writes after
    // HWND_TOPMOST is neither, so the raising side has to read the note again after its write.
    TIP.with_borrow_mut(|tip| tip.note(ticket, windows));
    pass_mouse_through(windows)
}

fn pass_mouse_through(windows: &[HWND]) -> Result<(), String> {
    if windows.is_empty() {
        return Err("the window of the tooltip was not found".to_string());
    }
    windows.iter().try_for_each(|&hwnd| let_mouse_through(hwnd))
}

fn ex_style(hwnd: HWND) -> isize {
    // SAFETY: GetWindowLongPtrW accepts any window handle and gives 0 when it is gone.
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) }
}

/// マウスを下の窓へ通す印を付け、前面を取らずに一番手前へ置く。
fn let_mouse_through(hwnd: HWND) -> Result<(), String> {
    // A window drawn by DirectComposition passes the mouse only with both LAYERED and TRANSPARENT.
    const MARKS: isize = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as isize;
    // SAFETY: SetWindowLongPtrW accepts any window handle and only fails when it is gone.
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style(hwnd) | MARKS) };
    let style = ex_style(hwnd);
    if style & MARKS != MARKS {
        let e = windows_core::Error::from_thread();
        return Err(format!("SetWindowLongPtrW: left style {style:#x}: {e}"));
    }
    // SAFETY: `hwnd` may be gone by now, which only makes the call fail.
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED) as u32,
        )
    }
    .ok()
    .map_err(call("SetWindowPos"))
}

fn finish(ticket: Ticket) {
    debug!(
        event = "reactor_part_closed",
        ticket,
        outcome = ?PartEnd::Dismissed,
        "[tooltip::finish] tooltip closed"
    );
    report(ticket, PartEnd::Dismissed);
}

fn fail(ticket: Ticket, job: &'static str, detail: String) {
    error!(
        event = "reactor_job_failed",
        ticket,
        job,
        detail = %detail,
        "[tooltip::fail] tooltip job failed"
    );
    report(ticket, PartEnd::Failed { detail });
}

fn report(ticket: Ticket, end: PartEnd) {
    if let Some(report) = TIP.with_borrow(|tip| tip.report) {
        report(ticket, end);
    }
}

#[cfg(test)]
#[path = "tooltip_tests.rs"]
pub(super) mod tests;
