//! メニューで指している行の決め方と、その行の矩形。

use tracing::warn;
use windows_core::{EventRevoker, IInspectable, Interface};

use super::menu_picture::call;
use crate::api::{ItemId, PointedRow, ScreenRect};
use crate::bindings::{
    ClientToScreen, HWND, IFrameworkElement, IUIElement, MenuFlyoutItemBase, POINT, Point,
    UIElement,
};

/// 行の上に来た・行から去ったことを伝える WinUI3 のイベント。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    PointerEntered,
    GotFocus,
    PointerExited,
    LostFocus,
}

impl Signal {
    fn arrives(self) -> bool {
        matches!(self, Self::PointerEntered | Self::GotFocus)
    }
}

/// 今指している行の通し番号。
#[derive(Debug, Default)]
pub(super) struct PointedState(Option<u32>);

impl PointedState {
    /// 行 `row` のイベントを当てる。今の行が変わったら `true`。
    pub(super) fn apply(&mut self, signal: Signal, row: u32) -> bool {
        if signal.arrives() {
            self.arrive(row)
        } else {
            self.leave(row)
        }
    }

    /// カーソルか選択が `row` に来た。今の行が変わったら `true`。
    fn arrive(&mut self, row: u32) -> bool {
        self.0.replace(row) != Some(row)
    }

    /// カーソルか選択が `row` から去った。今の行が変わったら `true`。
    fn leave(&mut self, row: u32) -> bool {
        let current = self.0 == Some(row);
        if current {
            self.0 = None;
        }
        current
    }
}

/// 行の 4 つのイベントを登録する。登録できない物は記録だけして、行はそのまま使う。
pub(super) fn watch(
    element: &MenuFlyoutItemBase,
    row: u32,
    revokers: &mut Vec<EventRevoker>,
    notify: impl Fn(Signal, Option<&IInspectable>) + Copy + Send + Sync + 'static,
) {
    let element = match element.cast::<IUIElement>() {
        Ok(element) => element,
        Err(e) => {
            warn_unwatched(row, None, &e);
            return;
        }
    };
    let added = [
        (
            Signal::PointerEntered,
            element.PointerEntered(move |sender, _| {
                notify(Signal::PointerEntered, sender.as_ref());
            }),
        ),
        (
            Signal::GotFocus,
            element.GotFocus(move |sender, _| notify(Signal::GotFocus, sender.as_ref())),
        ),
        (
            Signal::PointerExited,
            element.PointerExited(move |sender, _| {
                notify(Signal::PointerExited, sender.as_ref());
            }),
        ),
        (
            Signal::LostFocus,
            element.LostFocus(move |sender, _| notify(Signal::LostFocus, sender.as_ref())),
        ),
    ];
    for (signal, added) in added {
        match added {
            Ok(revoker) => revokers.push(revoker),
            Err(e) => warn_unwatched(row, Some(signal), &e),
        }
    }
}

fn warn_unwatched(row: u32, signal: Option<Signal>, error: &windows_core::Error) {
    warn!(
        event = "menu_pointed_watch_failed",
        row,
        ?signal,
        error = %error,
        "[pointed::watch] menu row shown without telling that it is pointed at"
    );
}

/// 今の行が変わったときに主スレッドへ伝える中身。見出しと、矩形を読めない行は `None`。
pub(super) fn told(
    signal: Signal,
    item: Option<ItemId>,
    row: impl FnOnce() -> Result<ScreenRect, String>,
    stages: impl FnOnce() -> Vec<ScreenRect>,
) -> Option<PointedRow> {
    let id = item.filter(|_| signal.arrives())?;
    match row() {
        Ok(row) => Some(PointedRow {
            id,
            row,
            stages: stages(),
        }),
        Err(detail) => {
            warn!(
                event = "menu_pointed_row_unreadable",
                item = id.0,
                detail = %detail,
                "[pointed::told] pointed menu row told as none"
            );
            None
        }
    }
}

/// 行の画面の矩形。`host` は XAML の島を載せた土台の窓。
pub(super) fn row_rect(sender: Option<&IInspectable>, host: HWND) -> Result<ScreenRect, String> {
    let sender = sender.ok_or("the event has no sender")?;
    let element = sender
        .cast::<IUIElement>()
        .map_err(call("cast IUIElement"))?;
    let left_top = element
        .TransformToVisual(None::<&UIElement>)
        .and_then(|to_root| to_root.TransformPoint(Point::default()))
        .map_err(call("TransformToVisual"))?;
    let size = sender
        .cast::<IFrameworkElement>()
        .and_then(|element| Ok((element.ActualWidth()?, element.ActualHeight()?)))
        .map_err(call("ActualWidth/ActualHeight"))?;
    let scale = element
        .XamlRoot()
        .and_then(|root| root.RasterizationScale())
        .map_err(call("RasterizationScale"))?;
    let mut origin = POINT::default();
    // SAFETY: ClientToScreen accepts any window handle and only writes the local point.
    if !unsafe { ClientToScreen(host, &mut origin) }.as_bool() {
        return Err(call("ClientToScreen")(windows_core::Error::from_thread()));
    }
    Ok(screen_rect(
        (left_top.x.into(), left_top.y.into()),
        size,
        scale,
        (origin.x, origin.y),
    ))
}

/// XAML の論理座標の矩形を、土台の窓の左上 `origin` を足して画面の物理ピクセルへ直す。
fn screen_rect(
    (x, y): (f64, f64),
    (width, height): (f64, f64),
    scale: f64,
    origin: (i32, i32),
) -> ScreenRect {
    let at = |origin: i32, offset: f64| origin.saturating_add((offset * scale).round() as i32);
    ScreenRect {
        left: at(origin.0, x),
        top: at(origin.1, y),
        right: at(origin.0, x + width),
        bottom: at(origin.1, y + height),
    }
}

#[cfg(test)]
#[path = "pointed_tests.rs"]
mod tests;
