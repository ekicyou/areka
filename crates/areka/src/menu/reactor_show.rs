//! 右クリックメニューを WinUI3 で出すか Win32 で出すかの分かれ道。

use areka_input::hold::HoldGuard;
use areka_reactor::{
    FoundationState, Outcome, PartDescription, PendingOutcome, PopupBounds, ScreenPoint,
    UnavailableReason,
};
use bevy_ecs::world::World;

use super::describe::describe;
use super::desk;
use super::runtime_guide::{add_guide, guide_wanted};
use super::trigger::{ReadyMenu, Via, log_shown};
use crate::reactor::ReactorDesk;

/// Win32 へ逃げた理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FallbackReason {
    Unavailable(UnavailableReason),
    DisplayFailed,
    NoReactorDesk,
}

/// 開く前の道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Route {
    WinUi,
    Win32(FallbackReason),
    Drop,
}

/// 土台の状態から開く前の道を決める（`None` は土台の資源が無い）。
pub(crate) fn route(state: Option<&FoundationState>) -> Route {
    match state {
        None => Route::Win32(FallbackReason::NoReactorDesk),
        Some(FoundationState::Starting | FoundationState::Usable) => Route::WinUi,
        Some(FoundationState::Unavailable(r)) => {
            Route::Win32(FallbackReason::Unavailable(r.clone()))
        }
        Some(FoundationState::Stopped) => Route::Drop,
    }
}

/// 届いた結果の道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OutcomeStep {
    Closed(Option<u32>),
    Fallback(FallbackReason),
    Drop,
}

/// 届いた結果から次の道を決める。
pub(crate) fn outcome_step(outcome: &Outcome) -> OutcomeStep {
    match outcome {
        Outcome::Selected(id) => OutcomeStep::Closed(Some(id.0)),
        Outcome::Dismissed => OutcomeStep::Closed(None),
        Outcome::Failed { .. } => OutcomeStep::Fallback(FallbackReason::DisplayFailed),
        Outcome::Unavailable(r) => OutcomeStep::Fallback(FallbackReason::Unavailable(r.clone())),
        Outcome::Stopped => OutcomeStep::Drop,
    }
}

/// WinUI3 で開いているメニュー（机に高々 1 つ）。結果を読む系が取り出して終える。
#[expect(dead_code, reason = "read by the per-tick outcome reader")]
pub(crate) struct OpenMenu {
    ready: ReadyMenu,
    source: OutcomeSource,
    close_sent: bool,
    /// 起動中に送ったときは、土台が使えるのを見るまで `None`。
    hold: Option<HoldGuard>,
}

/// 開いたメニューの結果の受け口。
#[expect(dead_code, reason = "read by the per-tick outcome reader")]
pub(crate) enum OutcomeSource {
    Reactor(PendingOutcome),
}

/// 送った時点で入力の門を閉じるか（起動中はメニューがまだ見えないので閉じない）。
pub(crate) fn holds_on_send(state: &FoundationState) -> bool {
    *state == FoundationState::Usable
}

/// 計画のできたメニューを、土台の状態で決めた道に乗せる。
pub(crate) fn begin(world: &mut World, ready: ReadyMenu) {
    let state = world
        .get_non_send_mut::<ReactorDesk>()
        .map(|mut desk| desk.foundation().state());
    take(world, ready, route(state.as_ref()));
}

/// 決めた道でメニューを進める。
pub(crate) fn take(world: &mut World, ready: ReadyMenu, route: Route) {
    match route {
        Route::WinUi => open_winui(world, ready),
        Route::Win32(reason) => fall_back(world, ready, reason),
        Route::Drop => drop(ready),
    }
}

fn open_winui(world: &mut World, ready: ReadyMenu) {
    let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() else {
        return fall_back(world, ready, FallbackReason::NoReactorDesk);
    };
    let foundation = reactor.foundation();
    let hold_now = holds_on_send(&foundation.state());
    let (x, y) = ready.request.screen_pos;
    let pending = foundation.open(
        ScreenPoint { x, y },
        PartDescription::Menu(describe(&ready.plan.entries, PopupBounds::WorkArea)),
    );
    log_shown(ready.request.scope, ready.plan.item_count(), Via::WinUi3);
    let hold = hold_now.then(areka_input::hold::engage);
    desk(world).open = Some(OpenMenu {
        ready,
        source: OutcomeSource::Reactor(pending),
        close_sent: false,
        hold,
    });
}

/// 逃げた記録を残し、案内を要るときだけ足して Win32 の道を起こす。入力の門は開いていること。
pub(crate) fn fall_back(world: &mut World, ready: ReadyMenu, reason: FallbackReason) {
    let scope = ready.request.scope;
    let mut desk = desk(world);
    if desk.fallback_warned {
        tracing::debug!(
            event = "menu_fallback",
            scope = scope,
            reason = ?reason,
            "[menu] fell back to the Win32 menu"
        );
    } else {
        desk.fallback_warned = true;
        tracing::warn!(
            event = "menu_fallback",
            scope = scope,
            reason = ?reason,
            "[menu] fell back to the Win32 menu"
        );
    }
    let spawn = desk.spawn_win32;
    let ready = match &reason {
        FallbackReason::Unavailable(r) if guide_wanted(&reason) => ReadyMenu {
            plan: add_guide(ready.plan, r.clone()),
            ..ready
        },
        _ => ready,
    };
    spawn(world, ready);
}

#[cfg(test)]
#[path = "reactor_show_tests.rs"]
mod reactor_show_tests;
