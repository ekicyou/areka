//! メニューで指している行の決め方と、その行の矩形。

use tracing::{debug, warn};
use windows_core::{EventRevoker, IInspectable, Interface};

use super::menu_picture::call;
use super::routed_handler::RoutedHandler;
use crate::api::{ItemId, PointedRow, ScreenRect};
use crate::bindings::{
    ClientToScreen, FocusState, GetCursorPos, HWND, IFrameworkElement, IUIElement,
    MenuFlyoutItemBase, POINT, Point, PointerEventHandler, UIElement,
};

/// カーソルの位置（画面の物理 px）。読めなければ `None`。
pub(super) type Cursor = Option<(i32, i32)>;

/// 行の上に来た・行から去った・行が動いたことを伝える合図。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    PointerEntered,
    PointerMoved,
    PointerExited,
    /// WinUI3 が何も知らせないまま、カーソルがメニューの外に在る。
    PointerOutside,
    GotFocus(FocusState),
    LostFocus,
    /// 一覧のスクロールや配置で、行の見える位置が変わった。
    ViewportChanged,
}

impl Signal {
    /// 記録に出す名前。
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::PointerEntered => "PointerEntered",
            Self::PointerMoved => "PointerMoved",
            Self::PointerExited => "PointerExited",
            Self::PointerOutside => "PointerOutside",
            Self::GotFocus(_) => "GotFocus",
            Self::LostFocus => "LostFocus",
            Self::ViewportChanged => "ViewportChanged",
        }
    }

    /// `GotFocus` のときの、選択が来たきっかけの名前。
    pub(super) fn focus_state(self) -> Option<&'static str> {
        let Self::GotFocus(state) = self else {
            return None;
        };
        Some(match state {
            FocusState::Unfocused => "Unfocused",
            FocusState::Pointer => "Pointer",
            FocusState::Keyboard => "Keyboard",
            FocusState::Programmatic => "Programmatic",
            _ => "Unknown",
        })
    }
}

/// 今の行を決めた物。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Setter {
    Pointer,
    Key,
}

/// 合図を当てた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Applied {
    /// 今の行が変わった。
    pub(super) changed: bool,
    /// 今の行を主スレッドへ知らせる。
    pub(super) tell: bool,
    /// 記録に残す。
    pub(super) record: bool,
}

/// 今指している行の通し番号と、それを決めた物。
#[derive(Debug, Default)]
pub(super) struct PointedState {
    current: Option<(u32, Setter)>,
    /// 最後に選択のキーを押したときのカーソルの位置。手がカーソルを動かすまで持つ。
    key_cursor: Cursor,
}

impl PointedState {
    /// 行 `row` の合図を当てる。`cursor` は今のカーソルの位置。
    pub(super) fn apply(&mut self, signal: Signal, row: u32, cursor: Cursor) -> Applied {
        let before = self.current;
        if self.counts(signal, cursor) {
            match signal {
                Signal::GotFocus(_) => {
                    self.current = Some((row, Setter::Key));
                    self.key_cursor = cursor;
                }
                Signal::PointerEntered | Signal::PointerMoved => {
                    self.current = Some((row, Setter::Pointer));
                    self.key_cursor = None;
                }
                Signal::PointerExited | Signal::PointerOutside | Signal::LostFocus => {
                    self.current = self.current.filter(|(current, _)| *current != row);
                }
                Signal::ViewportChanged => {}
            }
        }
        let is_current = self.current.is_some_and(|(current, _)| current == row);
        let changed = before.map(|(row, _)| row) != self.current.map(|(row, _)| row);
        Applied {
            changed,
            tell: changed || (signal == Signal::ViewportChanged && is_current),
            // These two arrive again and again while the pointer or the list moves.
            record: match signal {
                Signal::PointerMoved => before != self.current,
                Signal::ViewportChanged => is_current,
                _ => true,
            },
        }
    }

    fn counts(&self, signal: Signal, cursor: Cursor) -> bool {
        match signal {
            // WinUI also moves the focus when a submenu opens or closes under a resting pointer.
            Signal::GotFocus(state) => state == FocusState::Keyboard,
            // Scrolling by key brings other rows under a pointer that no hand has moved.
            Signal::PointerEntered | Signal::PointerMoved | Signal::PointerExited => {
                cursor.is_none() || cursor != self.key_cursor
            }
            Signal::PointerOutside | Signal::LostFocus | Signal::ViewportChanged => true,
        }
    }

    pub(super) fn current(&self) -> Option<(u32, Setter)> {
        self.current
    }

    /// カーソルが外へ出ていないかを見に行く行。
    pub(super) fn leavable(&self) -> Option<u32> {
        self.current
            .filter(|(_, setter)| *setter == Setter::Pointer)
            .map(|(row, _)| row)
    }
}

/// カーソルが、開いているどの段の中にも無いか。
pub(super) fn is_outside((x, y): (i32, i32), stages: &[ScreenRect]) -> bool {
    !stages
        .iter()
        .any(|s| (s.left..s.right).contains(&x) && (s.top..s.bottom).contains(&y))
}

/// 今のカーソルの位置。
pub(super) fn cursor() -> Cursor {
    let mut at = POINT::default();
    // SAFETY: GetCursorPos only writes the local point.
    if unsafe { GetCursorPos(&mut at) }.as_bool() {
        return Some((at.x, at.y));
    }
    debug!(
        error = %windows_core::Error::from_thread(),
        "[pointed::cursor] cursor position unreadable"
    );
    None
}

/// メニューの行に登録した受け手。落とすと全部取り消す。
#[derive(Default)]
pub(super) struct Registrations {
    pub(super) events: Vec<EventRevoker>,
    routed: Vec<RoutedHandler>,
}

/// 行のイベントを登録する。登録できない物は記録だけして、行はそのまま使う。
pub(super) fn watch(
    element: &MenuFlyoutItemBase,
    row: u32,
    registrations: &mut Registrations,
    notify: impl Fn(Signal, Option<&IInspectable>) + Copy + Send + Sync + 'static,
) {
    let casts = element
        .cast::<IUIElement>()
        .and_then(|ui| Ok((ui, element.cast::<IFrameworkElement>()?)));
    let (ui, framework) = match casts {
        Ok(casts) => casts,
        Err(e) => {
            warn_unwatched(row, "all", &e);
            return;
        }
    };
    // WinUI's submenu rows mark the pointer events as handled, so a plain registration never sees them.
    let routed = [
        (Signal::PointerEntered, UIElement::PointerEnteredEvent()),
        (Signal::PointerMoved, UIElement::PointerMovedEvent()),
        (Signal::PointerExited, UIElement::PointerExitedEvent()),
    ];
    for (signal, event) in routed {
        let handler = PointerEventHandler::new(move |sender, _| notify(signal, sender.as_ref()));
        match event.and_then(|event| RoutedHandler::add(&ui, event, handler)) {
            Ok(added) => registrations.routed.push(added),
            Err(e) => warn_unwatched(row, signal.name(), &e),
        }
    }
    let events = [
        (
            "GotFocus",
            ui.GotFocus(move |sender, _| {
                notify(
                    Signal::GotFocus(focus_state(sender.as_ref())),
                    sender.as_ref(),
                );
            }),
        ),
        (
            "LostFocus",
            ui.LostFocus(move |sender, _| notify(Signal::LostFocus, sender.as_ref())),
        ),
        (
            "EffectiveViewportChanged",
            framework.EffectiveViewportChanged(move |sender, _| {
                let sender = sender.as_ref().and_then(|element| element.cast().ok());
                notify(Signal::ViewportChanged, sender.as_ref());
            }),
        ),
    ];
    for (event, added) in events {
        match added {
            Ok(revoker) => registrations.events.push(revoker),
            Err(e) => warn_unwatched(row, event, &e),
        }
    }
}

/// 選択が来たきっかけ。読めなければ、キーの分に数えない値にする。
fn focus_state(sender: Option<&IInspectable>) -> FocusState {
    let read = sender
        .ok_or_else(|| "the event has no sender".to_string())
        .and_then(|sender| {
            sender
                .cast::<IUIElement>()
                .and_then(|element| element.FocusState())
                .map_err(call("FocusState"))
        });
    read.unwrap_or_else(|detail| {
        warn!(
            event = "menu_pointed_focus_state_unreadable",
            detail = %detail,
            "[pointed::focus_state] the focus is not counted as moved by a key"
        );
        FocusState::Unfocused
    })
}

fn warn_unwatched(row: u32, signal: &str, error: &windows_core::Error) {
    warn!(
        event = "menu_pointed_watch_failed",
        row,
        signal,
        error = %error,
        "[pointed::watch] menu row shown without telling that it is pointed at"
    );
}

/// 今の行について主スレッドへ伝える中身。`item` は今の行の項目で、見出しと「行が無い」は `None`。矩形を読めない行も `None` になる。
pub(super) fn told(
    item: Option<ItemId>,
    row: impl FnOnce() -> Result<ScreenRect, String>,
    stages: impl FnOnce() -> Vec<ScreenRect>,
) -> Option<PointedRow> {
    let id = item?;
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
