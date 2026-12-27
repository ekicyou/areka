//! 主スレッドと reactor のスレッドの間の線を渡る型。

use std::time::Duration;

use crate::api::{
    IconId, ItemId, Notice, PageRequest, PartDescription, PointedRow, ScreenPoint,
    SettingsWindowDescription, TextWindowDescription, TextWindowId, TrayIcon, UnavailableReason,
};

/// 結果の受け口を引く番号。
pub(crate) type Ticket = u64;

/// 主スレッド → reactor のスレッド（送った順）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Job {
    Open {
        ticket: Ticket,
        at: ScreenPoint,
        part: PartDescription,
    },
    Close {
        ticket: Ticket,
    },
    SetIcon {
        id: IconId,
        icon: TrayIcon,
    },
    RemoveIcon {
        id: IconId,
    },
    ClearIcons,
    ReleaseForeground,
    ShowTextWindow(TextWindowId, Box<TextWindowDescription>),
    ShowSettingsWindow(Box<SettingsWindowDescription>, PageRequest),
    RefreshSettingsWindow(Box<SettingsWindowDescription>),
    Stop,
}

/// reactor のスレッド → 主スレッド（出た順）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    Ready {
        startup: Duration,
    },
    PartOpened {
        ticket: Ticket,
    },
    /// 指している行が変わった。`pointed` は項目を指していなければ `None`。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "メニューの行のイベントを登録するまで送り手が無い")
    )]
    PartPointed {
        ticket: Ticket,
        pointed: Option<PointedRow>,
    },
    PartOutcome {
        ticket: Ticket,
        end: PartEnd,
    },
    Ended(EndCause),
    Notice(Notice),
}

/// 部品の終わり。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PartEnd {
    Selected(ItemId),
    Dismissed,
    Failed { detail: String },
}

/// スレッドの終わりの理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EndCause {
    /// 準備が通らず入口を呼ばなかった。
    Prep(UnavailableReason),
    /// 入口が Err を返した。
    EntryFailed,
    /// 入口が Ok で戻った。
    Returned,
    /// 入口の外で panic した。
    Unwound,
}
