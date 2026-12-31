//! ツールチップの注文・報告・使えるかの印。

use std::sync::mpsc::Sender;

use bevy_ecs::prelude::Resource;

/// 画面の矩形（物理ピクセル・右と下は含まない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// ツールチップを出す求め。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipRequest {
    /// 出す文字。改行の文字だけが改行になる。
    pub text: String,
    /// カーソルの点（画面を決め、左右の基準にする）。
    pub at: (i32, i32),
    /// 覆ってはならない範囲。
    pub avoid: TooltipRect,
}

/// 出したツールチップ 1 つの番号（使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipId(pub u64);

/// 出したツールチップの進み具合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipProgress {
    Opening,
    Shown,
    Closed,
    Failed(String),
}

/// areka-input から土台を持つ層への注文。
#[derive(Debug, PartialEq, Eq)]
pub enum TooltipOrder {
    Show {
        id: TooltipId,
        request: TooltipRequest,
    },
    Hide {
        id: TooltipId,
    },
    /// 出す機会が来たが、印が「使えない」だった。
    Declined,
}

/// 土台を持つ層から areka-input への報告。
#[derive(Debug, PartialEq, Eq)]
pub struct TooltipReport {
    pub id: TooltipId,
    pub progress: TooltipProgress,
}

/// 土台が今使えるか（資源が無ければ「使えない」）。
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub enum TooltipAvailability {
    Ready,
    Starting,
    Unavailable(String),
}

/// 2 本の線の端（注文の受信端は土台を持つ層、報告の受信端は areka-input が持つ）。
#[derive(Resource)]
pub struct TooltipLines {
    pub orders: Sender<TooltipOrder>,
    pub reports: Sender<TooltipReport>,
}
