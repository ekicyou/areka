//! ツールチップの注文を土台の仕事に移し、進み具合を報告する。土台が使えるかの印もここが書く。

use std::sync::mpsc::{Receiver, Sender};

use areka_input::char_watch::tooltip_turn::TooltipOrdersRx;
use areka_input::input_slot::InputSlot;
use areka_interface::tooltip::{
    TooltipAvailability, TooltipId, TooltipLines, TooltipOrder, TooltipProgress, TooltipReport,
    TooltipRequest,
};
use areka_reactor::{
    FoundationState, Outcome, PartDescription, PendingOutcome, ScreenPoint, ScreenRect,
    TooltipDescription,
};
use bevy_ecs::prelude::*;
#[cfg(test)]
use std::{cell::RefCell, rc::Rc};
use tracing::warn;
use wintf::ecs::window::BandCeiling;
use wintf::ecs::world::TickWaker;
use wintf::ecs::{Input, WindowHandle};

use super::{ReactorDesk, ReactorPumped};

/// ツールチップの窓口の持ち物（プロセスに 1 つ）。
struct TooltipDesk {
    orders: Receiver<TooltipOrder>,
    reports: Sender<TooltipReport>,
    live: Option<Live>,
    /// 消したが、結果がまだ届かないもの。先に落とすと、土台が捨てた結果を 1 回ごとに記録する。
    closing: Vec<Part>,
    /// 記録を出した「使えない」理由。
    said: Vec<FoundationState>,
}

/// 最後に出し、まだ消していない、結果の届いていないツールチップ。
struct Live {
    id: TooltipId,
    part: Part,
    /// 開いたことを報告した。
    shown: bool,
}

/// 土台へ頼んだツールチップの受け口。
enum Part {
    Reactor(PendingOutcome),
    #[cfg(test)]
    Fake(Rc<RefCell<tests::FakePart>>),
}

/// 土台を据えた後に 1 回呼ぶ。印と持ち物と、ゴーストの窓が手前へ出ない相手（出ているツールチップ）を World へ据え、
/// 注文を取り出す系と、進み具合の変化を報告して次の刻みを起こす系を足す。
pub(super) fn install(world: &mut World) {
    let TooltipOrdersRx(orders) = world
        .remove_non_send()
        .expect("areka-input の登録がツールチップの線を作る");
    let reports = world.resource::<TooltipLines>().reports.clone();
    world.insert_non_send(TooltipDesk {
        orders,
        reports,
        live: None,
        closing: Vec::new(),
        said: Vec::new(),
    });
    mark_availability(world);
    world.insert_resource(BandCeiling(|| {
        areka_reactor::tooltip_window().map(WindowHandle::from_raw)
    }));
    world.resource_mut::<Schedules>().add_systems(
        Input,
        (
            take_orders.in_set(InputSlot::AfterCharWatch),
            wake_on_change.after(ReactorPumped),
        ),
    );
}

/// 番は汲む系より先に走るので、汲んだばかりの変化は次の刻みでしか読めない。
fn wake_on_change(mut desk: NonSendMut<TooltipDesk>) {
    if desk.report_change() {
        TickWaker::new().wake();
    }
}

/// 土台の今の状態を印に書く。状態が変わりうる所（据えた・汲んだ・止めた）で呼ぶ。
pub(super) fn mark_availability(world: &mut World) {
    let state = foundation_state(world);
    let now = match &state {
        FoundationState::Usable => TooltipAvailability::Ready,
        FoundationState::Starting => TooltipAvailability::Starting,
        FoundationState::Unavailable(_) | FoundationState::Stopped => {
            TooltipAvailability::Unavailable(unusable_reason(&state))
        }
    };
    world.insert_resource(now);
}

/// 土台を止めた後に呼ぶ。止めたことで済んだものを、次の刻みの番が読めるように報告する。
pub(super) fn report_stopped(world: &mut World) {
    mark_availability(world);
    if let Some(mut desk) = world.get_non_send_mut::<TooltipDesk>() {
        desk.report_change();
    }
}

/// 番の注文を、番が送った刻みのうちに土台の仕事へ移す（汲む系より前なので、開く仕事も閉じる仕事も遅れない）。
fn take_orders(world: &mut World) {
    while let Ok(order) = world.non_send::<TooltipDesk>().orders.try_recv() {
        match order {
            TooltipOrder::Show { id, request } => show(world, id, request),
            TooltipOrder::Hide { id } => hide(world, id),
            TooltipOrder::Declined => warn_unusable(world),
        }
    }
}

/// 使えない理由ごとに 1 回だけ記録する。
fn warn_unusable(world: &mut World) {
    let state = foundation_state(world);
    let reason = unusable_reason(&state);
    let said = &mut world.non_send_mut::<TooltipDesk>().into_inner().said;
    if !said.contains(&state) {
        warn!(
            event = "tooltip_unavailable",
            reason, "土台が使えないので、ツールチップを出さない"
        );
        said.push(state);
    }
}

/// 前のものが在れば消して、新しいものを出す。
fn show(world: &mut World, id: TooltipId, request: TooltipRequest) {
    hide_live(world);
    // 土台は起動中の仕事を溜めて後で出すので、使えるとき以外は送らない。
    match foundation_state(world) {
        FoundationState::Usable => {
            let part = open(world, request);
            world.non_send_mut::<TooltipDesk>().live = Some(Live {
                id,
                part,
                shown: false,
            });
        }
        state => world
            .non_send::<TooltipDesk>()
            .report(id, TooltipProgress::Failed(unusable_reason(&state))),
    }
}

/// その番号のものが出ていれば消す。済んでいるか替わっていれば何もしない。
fn hide(world: &mut World, id: TooltipId) {
    let live = &world.non_send::<TooltipDesk>().live;
    if live.as_ref().is_some_and(|live| live.id == id) {
        hide_live(world);
    }
}

fn hide_live(world: &mut World) {
    if let Some(Live { part, .. }) = world.non_send_mut::<TooltipDesk>().live.take() {
        part.close(world);
        world.non_send_mut::<TooltipDesk>().closing.push(part);
    }
}

impl TooltipDesk {
    /// 済んだ受け口を片付け、出しているものの進み具合が変わっていれば報告する。報告したかを返す。
    fn report_change(&mut self) -> bool {
        self.closing.retain_mut(|part| part.take().is_none());
        let Some(live) = &mut self.live else {
            return false;
        };
        let id = live.id;
        let progress = if let Some(outcome) = live.part.take() {
            self.live = None;
            settled(outcome)
        } else if !live.shown && live.part.opened() {
            live.shown = true;
            TooltipProgress::Shown
        } else {
            return false;
        };
        self.report(id, progress);
        true
    }

    fn report(&self, id: TooltipId, progress: TooltipProgress) {
        // 受信端は同じ World が持つので、送れないのは World が壊れるときだけ。
        let _ = self.reports.send(TooltipReport { id, progress });
    }
}

fn settled(outcome: Outcome) -> TooltipProgress {
    match outcome {
        Outcome::Dismissed | Outcome::Selected(_) => TooltipProgress::Closed,
        Outcome::Failed { detail } => TooltipProgress::Failed(detail),
        Outcome::Unavailable(reason) => TooltipProgress::Failed(format!("{reason:?}")),
        Outcome::Stopped => TooltipProgress::Failed(unusable_reason(&FoundationState::Stopped)),
    }
}

fn unusable_reason(state: &FoundationState) -> String {
    match state {
        FoundationState::Unavailable(reason) => format!("{reason:?}"),
        state => format!("{state:?}"),
    }
}

/// 土台の状態。終了の始末が土台を World から取り出した後は、止まったのと同じに扱う。
fn foundation_state(world: &mut World) -> FoundationState {
    #[cfg(test)]
    if let Some(fake) = world.get_non_send::<tests::FakeFoundation>() {
        return fake.state.clone();
    }
    world
        .get_non_send_mut::<ReactorDesk>()
        .map_or(FoundationState::Stopped, |mut reactor| {
            reactor.foundation().state()
        })
}

fn open(world: &mut World, request: TooltipRequest) -> Part {
    let at = ScreenPoint {
        x: request.at.0,
        y: request.at.1,
    };
    let part = PartDescription::Tooltip(TooltipDescription {
        text: request.text,
        avoid: ScreenRect {
            left: request.avoid.left,
            top: request.avoid.top,
            right: request.avoid.right,
            bottom: request.avoid.bottom,
        },
    });
    #[cfg(test)]
    if let Some(mut fake) = world.get_non_send_mut::<tests::FakeFoundation>() {
        return Part::Fake(fake.open(at, part));
    }
    Part::Reactor(
        world
            .non_send_mut::<ReactorDesk>()
            .foundation()
            .open(at, part),
    )
}

impl Part {
    fn take(&mut self) -> Option<Outcome> {
        match self {
            Part::Reactor(pending) => pending.take(),
            #[cfg(test)]
            Part::Fake(part) => part.borrow_mut().outcome.take(),
        }
    }

    fn opened(&self) -> bool {
        match self {
            Part::Reactor(pending) => pending.opened(),
            #[cfg(test)]
            Part::Fake(part) => part.borrow().opened,
        }
    }

    fn close(&self, world: &mut World) {
        match self {
            Part::Reactor(pending) => {
                if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
                    reactor.foundation().close(pending);
                }
            }
            #[cfg(test)]
            Part::Fake(part) => world.non_send_mut::<tests::FakeFoundation>().close(part),
        }
    }
}

#[cfg(test)]
#[path = "tooltip_tests.rs"]
mod tests;
