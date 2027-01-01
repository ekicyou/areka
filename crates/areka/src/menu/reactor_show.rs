//! 右クリックメニューを WinUI3 で出すか Win32 で出すかの分かれ道。

use areka_reactor::{
    FoundationState, ItemId, Outcome, PageRequest, PartDescription, PendingOutcome, PointedRow,
    PopupBounds, ScreenPoint, SettingsWindowDescription, TextWindowDescription, TextWindowId,
    UnavailableReason,
};
use areka_runtime::hold::HoldGuard;
use bevy_ecs::world::World;
use std::path::PathBuf;
#[cfg(test)]
use std::{cell::RefCell, rc::Rc};

use super::describe::describe;
use super::readme_window;
use super::runtime_guide::{add_guide, guide_wanted};
use super::trigger::{MenuOrigin, ReadyMenu, Via, act, log_shown, record_result};
use super::{MenuDesk, desk};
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
pub(crate) struct OpenMenu {
    /// 開いた順の通し番号（項目の番号はメニューごとに同じ数から始まる）。
    serial: u64,
    ready: ReadyMenu,
    source: OutcomeSource,
    close_sent: bool,
    /// 起動中に送ったときは、土台が使えるのを見るまで `None`。
    hold: Option<HoldGuard>,
}

/// 開いたメニューの結果の受け口。
pub(crate) enum OutcomeSource {
    Reactor(PendingOutcome),
    #[cfg(test)]
    Fake(Rc<RefCell<FakeFoundation>>),
}

impl OutcomeSource {
    fn take(&mut self) -> Option<Outcome> {
        match self {
            OutcomeSource::Reactor(pending) => pending.take(),
            #[cfg(test)]
            OutcomeSource::Fake(fake) => fake.borrow_mut().outcome.take(),
        }
    }

    fn pointed(&self) -> Option<PointedRow> {
        match self {
            OutcomeSource::Reactor(pending) => pending.pointed(),
            #[cfg(test)]
            OutcomeSource::Fake(fake) => fake.borrow().pointed.clone(),
        }
    }

    fn close(&self, world: &mut World) {
        match self {
            OutcomeSource::Reactor(pending) => {
                if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
                    reactor.foundation().close(pending);
                }
            }
            #[cfg(test)]
            OutcomeSource::Fake(fake) => fake.borrow_mut().closes += 1,
        }
    }
}

/// 試験用の土台の代役（World に `Rc<RefCell<FakeFoundation>>` を置くと本物の土台より先に使う）。
#[cfg(test)]
pub(crate) struct FakeFoundation {
    pub state: FoundationState,
    pub outcome: Option<Outcome>,
    pub opened: Vec<(ScreenPoint, PartDescription)>,
    pub closes: usize,
    pub releases: usize,
    /// 頼まれた文章の窓の鍵と、その時点の前面の戻しの回数。
    pub shown: Vec<(TextWindowId, usize)>,
    pub settings: Vec<(SettingsWindowDescription, PageRequest)>,
    pub refreshed: Vec<SettingsWindowDescription>,
    pub pointed: Option<PointedRow>,
}

pub(crate) fn foundation_state(world: &mut World) -> Option<FoundationState> {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        return Some(fake.borrow().state.clone());
    }
    world
        .get_non_send_mut::<ReactorDesk>()
        .map(|mut reactor| reactor.foundation().state())
}

fn open_part(world: &mut World, at: ScreenPoint, part: PartDescription) -> Option<OutcomeSource> {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        fake.borrow_mut().opened.push((at, part));
        return Some(OutcomeSource::Fake(Rc::clone(fake)));
    }
    let mut reactor = world.get_non_send_mut::<ReactorDesk>()?;
    Some(OutcomeSource::Reactor(reactor.foundation().open(at, part)))
}

/// アイコンの右クリックで取った前面を、メニューを開かずに戻す。選んだ項目の動作の後にも呼ぶ。
pub(crate) fn release_foreground(world: &mut World) {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        fake.borrow_mut().releases += 1;
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        reactor.foundation().release_foreground();
    }
}

/// 文章の窓を開く・前へ出すよう土台へ頼む。
pub(crate) fn show_text_window(
    world: &mut World,
    id: TextWindowId,
    description: TextWindowDescription,
) {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        let mut fake = fake.borrow_mut();
        let releases = fake.releases;
        fake.shown.push((id, releases));
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        reactor.foundation().show_text_window(id, description);
    }
}

/// 設定の窓を開く・前へ出すよう土台へ頼む。
pub(crate) fn show_settings_window(
    world: &mut World,
    description: SettingsWindowDescription,
    page: PageRequest,
) {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        fake.borrow_mut().settings.push((description, page));
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        reactor.foundation().show_settings_window(description, page);
    }
}

/// 開いている設定の窓の中身だけを替えるよう土台へ頼む。
pub(crate) fn refresh_settings_window(world: &mut World, description: SettingsWindowDescription) {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<Rc<RefCell<FakeFoundation>>>() {
        fake.borrow_mut().refreshed.push(description);
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        reactor.foundation().refresh_settings_window(description);
    }
}

/// 送った時点で入力の門を閉じるか（起動中はメニューがまだ見えないので閉じない）。
pub(crate) fn holds_on_send(state: &FoundationState) -> bool {
    *state == FoundationState::Usable
}

/// 計画のできたメニューを、土台の状態で決めた道に乗せる。
pub(crate) fn begin(world: &mut World, ready: ReadyMenu) {
    let state = foundation_state(world);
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
    let hold_now = foundation_state(world).is_some_and(|state| holds_on_send(&state));
    let (x, y) = ready.request.screen_pos;
    let part = PartDescription::Menu(describe(&ready.plan.entries, PopupBounds::WorkArea));
    let Some(source) = open_part(world, ScreenPoint { x, y }, part) else {
        return fall_back(world, ready, FallbackReason::NoReactorDesk);
    };
    log_shown(&ready.request, ready.plan.item_count(), Via::WinUi3);
    let hold = hold_now.then(areka_runtime::hold::engage);
    let mut desk = desk(world);
    desk.last_serial += 1;
    desk.open = Some(OpenMenu {
        serial: desk.last_serial,
        ready,
        source,
        close_sent: false,
        hold,
    });
}

/// 開いているメニューの通し番号と、指している項目。Win32 のメニューの間は `None`。
pub(super) fn pointed_row(world: &World) -> Option<(u64, PointedRow)> {
    let open = world.get_non_send::<MenuDesk>()?.open.as_ref()?;
    Some((open.serial, open.source.pointed()?))
}

/// 開いているメニューの項目 `item` の、サムネイルを探すフォルダの並び。サムネイルの対象でなければ `None`。
pub(super) fn thumbnail_dirs(world: &World, item: ItemId) -> Option<Vec<PathBuf>> {
    let open = world.get_non_send::<MenuDesk>()?.open.as_ref()?;
    open.ready.plan.thumbnail_dirs.get(&item.0).cloned()
}

/// 毎刻みの系（`Input` 段・汲む系と照会の返事の取り出しの後）。開いているメニューの結果を読む。
pub(crate) fn poll_menu_outcome(world: &mut World) {
    let Some(mut open) = world
        .get_non_send_mut::<MenuDesk>()
        .and_then(|mut desk| desk.open.take())
    else {
        return;
    };
    if open.hold.is_none() && foundation_state(world) == Some(FoundationState::Usable) {
        open.hold = Some(areka_runtime::hold::engage());
    }
    if !open.close_sent && !open.ready.request.alive(world) {
        open.source.close(world);
        open.close_sent = true;
    }
    match open.source.take() {
        Some(outcome) => settle(world, open, outcome),
        None => desk(world).open = Some(open),
    }
}

/// 届いた結果で終える。Win32 へ移るときは門を開けてから起こす（Win32 の道は自分で門を閉じる）。
fn settle(world: &mut World, open: OpenMenu, outcome: Outcome) {
    let OpenMenu { ready, hold, .. } = open;
    let (scope, origin) = (ready.request.scope, ready.request.origin_field());
    match outcome_step(&outcome) {
        OutcomeStep::Closed(id) => {
            let selected = record_result(&ready.request, &ready.plan, Ok(id));
            let deferred = readme_window::deferred_releases(world);
            act(world, &ready.request, selected);
            if id.is_some() && readme_window::deferred_releases(world) == deferred {
                release_foreground(world);
            }
        }
        OutcomeStep::Fallback(reason) => {
            if let Outcome::Failed { detail } = &outcome {
                tracing::error!(
                    event = "menu_display_failed",
                    scope = scope,
                    origin = origin,
                    via = "winui3",
                    detail = %detail,
                    "[menu] the WinUI3 menu could not be shown"
                );
            }
            drop(hold);
            if !ready.request.alive(world) {
                tracing::debug!(
                    event = "menu_window_gone",
                    scope = scope,
                    origin = origin,
                    "[menu] window gone before falling back to the Win32 menu"
                );
                return;
            }
            fall_back(world, ready, reason);
        }
        OutcomeStep::Drop => {}
    }
}

/// 逃げた記録を残し、案内を要るときだけ足して Win32 の道を起こす。入力の門は開いていること。
/// リンクのメニューには案内を足さない。
pub(crate) fn fall_back(world: &mut World, ready: ReadyMenu, reason: FallbackReason) {
    let (scope, origin) = (ready.request.scope, ready.request.origin_field());
    let mut desk = desk(world);
    if desk.fallback_warned {
        tracing::debug!(
            event = "menu_fallback",
            scope = scope,
            origin = origin,
            reason = ?reason,
            "[menu] fell back to the Win32 menu"
        );
    } else {
        desk.fallback_warned = true;
        tracing::warn!(
            event = "menu_fallback",
            scope = scope,
            origin = origin,
            reason = ?reason,
            "[menu] fell back to the Win32 menu"
        );
    }
    let spawn = desk.spawn_win32;
    let ready = match &reason {
        FallbackReason::Unavailable(r)
            if guide_wanted(&reason) && ready.request.origin != MenuOrigin::Link =>
        {
            ReadyMenu {
                plan: add_guide(ready.plan, r.clone()),
                ..ready
            }
        }
        _ => ready,
    };
    spawn(world, ready);
}

#[cfg(test)]
#[path = "reactor_show_tests.rs"]
mod reactor_show_tests;

#[cfg(test)]
#[path = "reactor_show_poll_tests.rs"]
mod reactor_show_poll_tests;
