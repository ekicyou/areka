//! 相手の窓の隣——自分の窓の一式を、相手の窓の直上か直下へ置くかどうかの判断。

use super::BandOp;
use crate::bindings::HWND;

/// 相手の窓のどちら側に居るか（手前・奥）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesideSide {
    Front,
    Back,
}

/// 測った重なりの 1 枚。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stacked {
    pub(crate) hwnd: HWND,
    pub(crate) kind: StackKind,
    pub(crate) topmost: bool,
}

/// 重なりの中の窓の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StackKind {
    /// 一緒に移す自分の窓
    Own,
    Target,
    /// 見えるほかのアプリの窓
    OtherApp,
    /// 見えない窓・自分のプロセスのほかの窓
    Ignored,
}

/// 前後の順の直し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BesideMove {
    Keep,
    Band(BandOp),
    /// この窓の直後（1 つ奥）へ置く
    After(HWND),
}

/// 純関数：重なり（手前から奥）と「常に手前」の印から、直すか・どこへ置くかを決める。
///
/// 相手が重なりに居なければ、相手なし（`side` が `None`）と同じに扱う。自分の窓どうしの並びは
/// 見ない（書く側が今の並びを保つ）。
pub(crate) fn decide_beside(
    stack: &[Stacked],
    side: Option<BesideSide>,
    stay_on_top: bool,
) -> BesideMove {
    let is_own = |w: &Stacked| w.kind == StackKind::Own;
    let leftover = !stay_on_top && stack.iter().any(|w| is_own(w) && w.topmost);
    let at = stack.iter().position(|w| w.kind == StackKind::Target);
    let (Some(side), Some(at)) = (side, at) else {
        return if leftover {
            BesideMove::Band(BandOp::Leave)
        } else {
            BesideMove::Keep
        };
    };
    let (before, target, behind) = (&stack[..at], &stack[at], &stack[at + 1..]);
    if stay_on_top && !target.topmost {
        return BesideMove::Keep;
    }
    match side {
        BesideSide::Front => {
            if leftover && !target.topmost {
                return BesideMove::Band(BandOp::Leave);
            }
            if !behind.iter().any(is_own) {
                return BesideMove::Keep;
            }
            match before.iter().rfind(|w| !is_own(w)) {
                Some(previous) if previous.topmost == target.topmost => {
                    BesideMove::After(previous.hwnd)
                }
                _ if target.topmost => BesideMove::Band(BandOp::Enter),
                _ => BesideMove::Band(BandOp::Raise),
            }
        }
        BesideSide::Back => {
            let last_own = behind.iter().rposition(is_own).unwrap_or(0);
            let interrupted = behind[..last_own]
                .iter()
                .any(|w| w.kind == StackKind::OtherApp);
            let outside = target.topmost && behind.iter().any(|w| is_own(w) && !w.topmost);
            if outside || interrupted || before.iter().any(is_own) {
                BesideMove::After(target.hwnd)
            } else {
                BesideMove::Keep
            }
        }
    }
}

#[cfg(test)]
#[path = "window_beside_tests.rs"]
mod tests;
