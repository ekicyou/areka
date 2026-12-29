//! ツールチップの口（[`TooltipPort`]）の中身。番の求めを土台の仕事に移し、届いた結果を控える。

use areka_input::tooltip_port::{
    TooltipId, TooltipPort, TooltipProgress, TooltipReady, TooltipRequest,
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

/// 口の持ち物（プロセスに 1 つ）。
#[derive(Default)]
struct TooltipDesk {
    next: u64,
    live: Option<Live>,
    /// 消したが、結果がまだ届かないもの。先に落とすと、土台が捨てた結果を 1 回ごとに記録する。
    closing: Vec<Part>,
    /// 記録を出した「使えない」理由。
    said: Vec<FoundationState>,
}

/// 最後に出し、まだ消していないツールチップ。
struct Live {
    id: TooltipId,
    /// 結果が届いたら空になる（受け口からは 1 回しか取れないので、答えは `progress` に控える）。
    part: Option<Part>,
    progress: TooltipProgress,
}

/// 土台へ頼んだツールチップの受け口。
enum Part {
    Reactor(PendingOutcome),
    #[cfg(test)]
    Fake(Rc<RefCell<tests::FakePart>>),
}

/// 口と持ち物と、ゴーストの窓が手前へ出ない相手（出ているツールチップ）を World へ据え、
/// 進み具合の変化で次の刻みを起こす系を足す（1 回）。
pub(super) fn install(world: &mut World) {
    world.insert_non_send(TooltipDesk::default());
    world.insert_resource(TooltipPort {
        ready,
        show,
        hide,
        progress,
    });
    world.insert_resource(BandCeiling(|| {
        areka_reactor::tooltip_window().map(WindowHandle::from_raw)
    }));
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, wake_on_change.after(ReactorPumped));
}

/// 番は汲む系より先に走るので、汲んだばかりの変化は次の刻みでしか読めない。
fn wake_on_change(mut desk: NonSendMut<TooltipDesk>) {
    if desk.refresh() {
        TickWaker::new().wake();
    }
}

fn ready(world: &mut World) -> TooltipReady {
    let state = foundation_state(world);
    match state {
        FoundationState::Usable => return TooltipReady::Ready,
        FoundationState::Starting => return TooltipReady::Starting,
        FoundationState::Unavailable(_) | FoundationState::Stopped => {}
    }
    let reason = unusable_reason(&state);
    let said = &mut world.non_send_mut::<TooltipDesk>().into_inner().said;
    if !said.contains(&state) {
        warn!(
            event = "tooltip_unavailable",
            reason, "土台が使えないので、ツールチップを出さない"
        );
        said.push(state);
    }
    TooltipReady::Unavailable(reason)
}

fn show(world: &mut World, request: TooltipRequest) -> TooltipId {
    hide_live(world);
    // 土台は起動中の仕事を溜めて後で出すので、使えるとき以外は送らない。
    let (part, progress) = match foundation_state(world) {
        FoundationState::Usable => (Some(open(world, request)), TooltipProgress::Opening),
        state => (None, TooltipProgress::Failed(unusable_reason(&state))),
    };
    let mut desk = world.non_send_mut::<TooltipDesk>();
    let id = TooltipId(desk.next);
    desk.next += 1;
    desk.live = Some(Live { id, part, progress });
    id
}

fn hide(world: &mut World, id: TooltipId) {
    let desk = world.non_send::<TooltipDesk>();
    if desk.live.as_ref().is_some_and(|live| live.id == id) {
        hide_live(world);
    }
}

fn hide_live(world: &mut World) {
    let mut desk = world.non_send_mut::<TooltipDesk>();
    desk.refresh();
    if let Some(part) = desk.live.take().and_then(|live| live.part) {
        part.close(world);
        world.non_send_mut::<TooltipDesk>().closing.push(part);
    }
}

fn progress(world: &mut World, id: TooltipId) -> TooltipProgress {
    let mut desk = world.non_send_mut::<TooltipDesk>();
    desk.refresh();
    match &desk.live {
        Some(live) if live.id == id => live.progress.clone(),
        _ => TooltipProgress::Closed,
    }
}

impl TooltipDesk {
    /// 届いた結果を控え、済んだ受け口を片付ける。出しているものの進み具合が変わったかを返す。
    fn refresh(&mut self) -> bool {
        self.closing.retain_mut(|part| part.take().is_none());
        let Some(live) = &mut self.live else {
            return false;
        };
        let Some(part) = &mut live.part else {
            return false;
        };
        let now = match part.take() {
            Some(outcome) => {
                live.part = None;
                settled(outcome)
            }
            None if part.opened() => TooltipProgress::Shown,
            None => TooltipProgress::Opening,
        };
        let changed = now != live.progress;
        live.progress = now;
        changed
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
