//! ツールチップを出し消しする口と、そこで渡す型。
//!
//! 型と関数の形はここが持ち、中身は本体が World に据える。呼ぶのは主スレッドだけで、どれも待たない。
//! 口が据わっていない World は、使えない（`tooltip_port_missing`）と同じに扱う。

use bevy_ecs::prelude::*;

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

/// ツールチップが今使えるか。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipReady {
    Ready,
    Starting,
    Unavailable(String),
}

/// 出したツールチップの進み具合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipProgress {
    Opening,
    Shown,
    Closed,
    Failed(String),
}

/// 本体が据えるツールチップの口。
#[derive(Resource, Clone, Copy)]
pub struct TooltipPort {
    /// 出す機会が来たときだけ呼ぶ（使えない理由の記録を兼ねる）。
    pub ready: fn(&mut World) -> TooltipReady,
    /// 前のものが在れば消して、新しいものを出す。
    pub show: fn(&mut World, TooltipRequest) -> TooltipId,
    /// その番号のものが出ていれば消す。替わっていれば何もしない。
    pub hide: fn(&mut World, TooltipId),
    pub progress: fn(&mut World, TooltipId) -> TooltipProgress,
}
