//! ツールチップの窓口の決定論テスト。土台は代役を使い、窓は出さない。

use std::sync::mpsc;

use super::*;
use areka_input::input_slot::register_input_slots;
use areka_interface::tooltip::TooltipRect;
use areka_reactor::{StartFailure, UnavailableReason};
use bevy_ecs::system::{IntoSystem, System};
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::EcsWorld;
use wintf::ecs::world::tick_waker::testing;

/// 代役の土台が開いたツールチップ 1 つ。
#[derive(Default)]
pub(super) struct FakePart {
    pub opened: bool,
    pub outcome: Option<Outcome>,
}

/// 代役の土台へ届いた仕事（数は開いた順の番号）。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum FakeJob {
    Open(ScreenPoint, PartDescription),
    Close(usize),
}

/// 試験用の土台の代役（World に置くと本物の土台より先に使う）。
pub(super) struct FakeFoundation {
    pub state: FoundationState,
    pub parts: Vec<Rc<RefCell<FakePart>>>,
    pub jobs: Vec<FakeJob>,
}

impl FakeFoundation {
    pub fn open(&mut self, at: ScreenPoint, part: PartDescription) -> Rc<RefCell<FakePart>> {
        self.jobs.push(FakeJob::Open(at, part));
        let part = Rc::<RefCell<FakePart>>::default();
        self.parts.push(Rc::clone(&part));
        part
    }

    pub fn close(&mut self, part: &Rc<RefCell<FakePart>>) {
        let index = self.parts.iter().position(|p| Rc::ptr_eq(p, part));
        self.jobs.push(FakeJob::Close(index.unwrap()));
    }
}

/// 窓口が送った報告の受信端。
struct ReportsRx(Receiver<TooltipReport>);

/// 番の側の線の端だけを据えた World。
fn bare_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    let (orders, orders_rx) = mpsc::channel();
    let (reports, reports_rx) = mpsc::channel();
    world.insert_resource(TooltipLines { orders, reports });
    world.insert_non_send(TooltipOrdersRx(orders_rx));
    world.insert_non_send(ReportsRx(reports_rx));
    world
}

fn world(state: FoundationState) -> World {
    let mut world = bare_world();
    register_input_slots(&mut world);
    world.insert_non_send(FakeFoundation {
        state,
        parts: Vec::new(),
        jobs: Vec::new(),
    });
    install(&mut world);
    world
}

fn usable() -> World {
    world(FoundationState::Usable)
}

fn fake(world: &mut World) -> Mut<'_, FakeFoundation> {
    world.non_send_mut::<FakeFoundation>()
}

/// 注文を並べ、1 刻み回して、その刻みに届いた報告を返す。
fn tick(world: &mut World, orders: impl IntoIterator<Item = TooltipOrder>) -> Vec<TooltipReport> {
    for order in orders {
        world.resource::<TooltipLines>().orders.send(order).unwrap();
    }
    world.run_schedule(Input);
    world.non_send::<ReportsRx>().0.try_iter().collect()
}

fn show(id: u64) -> TooltipOrder {
    TooltipOrder::Show {
        id: TooltipId(id),
        request: request("頭"),
    }
}

fn hide(id: u64) -> TooltipOrder {
    TooltipOrder::Hide { id: TooltipId(id) }
}

fn report(id: u64, progress: TooltipProgress) -> TooltipReport {
    TooltipReport {
        id: TooltipId(id),
        progress,
    }
}

fn request(text: &str) -> TooltipRequest {
    TooltipRequest {
        text: text.to_owned(),
        at: (-10, 20),
        avoid: TooltipRect {
            left: -42,
            top: -12,
            right: 22,
            bottom: 52,
        },
    }
}

fn open_part(world: &mut World, part: usize) {
    fake(world).parts[part].borrow_mut().opened = true;
}

fn finish(world: &mut World, part: usize, outcome: Outcome) {
    fake(world).parts[part].borrow_mut().outcome = Some(outcome);
}

fn closes(world: &mut World) -> Vec<usize> {
    fake(world)
        .jobs
        .iter()
        .filter_map(|job| match job {
            FakeJob::Close(part) => Some(*part),
            FakeJob::Open(..) => None,
        })
        .collect()
}

#[test]
fn the_mark_is_written_for_each_foundation_state_at_the_install() {
    let missing = FoundationState::Unavailable(UnavailableReason::RuntimeMissing);
    for (state, mark) in [
        (FoundationState::Usable, TooltipAvailability::Ready),
        (FoundationState::Starting, TooltipAvailability::Starting),
        (
            missing,
            TooltipAvailability::Unavailable("RuntimeMissing".into()),
        ),
        (
            FoundationState::Stopped,
            TooltipAvailability::Unavailable("Stopped".into()),
        ),
    ] {
        let world = world(state.clone());
        assert_eq!(*world.resource::<TooltipAvailability>(), mark, "{state:?}");
    }
}

#[test]
fn a_world_whose_foundation_was_taken_out_is_marked_unavailable() {
    let mut world = usable();
    world.remove_non_send::<FakeFoundation>();
    mark_availability(&mut world);
    assert_eq!(
        *world.resource::<TooltipAvailability>(),
        TooltipAvailability::Unavailable("Stopped".into())
    );
}

#[test]
fn each_reason_for_being_unusable_is_warned_once() {
    let mut world = usable();
    let missing = FoundationState::Unavailable(UnavailableReason::RuntimeMissing);
    let failed =
        FoundationState::Unavailable(UnavailableReason::StartFailed(StartFailure::TimedOut));
    let ((), events) = capture(|| {
        for state in [&missing, &missing, &failed, &missing, &failed] {
            fake(&mut world).state = state.clone();
            assert_eq!(tick(&mut world, [TooltipOrder::Declined]), []);
        }
    });
    let warned: Vec<_> = events
        .iter()
        .map(|e| (e.level, e.field_str("event"), e.field_str("reason")))
        .collect();
    assert_eq!(
        warned,
        [
            (
                Level::WARN,
                Some("tooltip_unavailable"),
                Some("RuntimeMissing")
            ),
            (
                Level::WARN,
                Some("tooltip_unavailable"),
                Some("StartFailed(TimedOut)")
            ),
        ]
    );
}

#[test]
fn an_order_opens_in_its_own_tick_with_the_text_the_point_and_the_avoided_range_as_they_are() {
    let mut world = usable();
    assert_eq!(tick(&mut world, [show(1)]), []);
    assert_eq!(
        fake(&mut world).jobs,
        [FakeJob::Open(
            ScreenPoint { x: -10, y: 20 },
            PartDescription::Tooltip(TooltipDescription {
                text: "頭".into(),
                avoid: ScreenRect {
                    left: -42,
                    top: -12,
                    right: 22,
                    bottom: 52,
                },
            }),
        )]
    );
}

#[test]
fn a_request_while_the_foundation_is_not_usable_fails_and_never_appears_later() {
    for (state, reason) in [
        (FoundationState::Starting, "Starting"),
        (
            FoundationState::Unavailable(UnavailableReason::EndedWhileRunning),
            "EndedWhileRunning",
        ),
        (FoundationState::Stopped, "Stopped"),
    ] {
        let mut world = world(state);
        let failed = report(1, TooltipProgress::Failed(reason.into()));
        assert_eq!(tick(&mut world, [show(1)]), [failed]);
        fake(&mut world).state = FoundationState::Usable;
        assert_eq!(tick(&mut world, []), [], "{reason}");
        assert!(fake(&mut world).jobs.is_empty(), "{reason}");
    }
}

#[test]
fn opening_and_closing_are_each_reported_once() {
    let mut world = usable();
    assert_eq!(tick(&mut world, [show(1)]), []);
    open_part(&mut world, 0);
    let shown = report(1, TooltipProgress::Shown);
    assert_eq!(tick(&mut world, []), [shown]);
    assert_eq!(tick(&mut world, []), []);
    finish(&mut world, 0, Outcome::Dismissed);
    let closed = report(1, TooltipProgress::Closed);
    assert_eq!(tick(&mut world, []), [closed]);
    assert_eq!(tick(&mut world, [hide(1)]), []);
    assert!(
        closes(&mut world).is_empty(),
        "nothing is left to close after it closed by itself"
    );
}

#[test]
fn a_failed_result_is_reported_once_with_its_reason() {
    for (outcome, reason) in [
        (
            Outcome::Failed {
                detail: "no window".into(),
            },
            "no window",
        ),
        (
            Outcome::Unavailable(UnavailableReason::EndedWhileRunning),
            "EndedWhileRunning",
        ),
        (Outcome::Stopped, "Stopped"),
    ] {
        let mut world = usable();
        tick(&mut world, [show(1)]);
        finish(&mut world, 0, outcome);
        let failed = report(1, TooltipProgress::Failed(reason.into()));
        assert_eq!(tick(&mut world, []), [failed]);
        assert_eq!(tick(&mut world, []), [], "{reason}");
    }
}

#[test]
fn what_the_stop_answered_is_reported_before_the_next_tick() {
    let mut world = usable();
    tick(&mut world, [show(1)]);
    finish(&mut world, 0, Outcome::Stopped);
    fake(&mut world).state = FoundationState::Stopped;
    report_stopped(&mut world);
    let reports: Vec<_> = world.non_send::<ReportsRx>().0.try_iter().collect();
    let failed = report(1, TooltipProgress::Failed("Stopped".into()));
    assert_eq!(reports, [failed]);
}

#[test]
fn a_new_request_closes_the_previous_one_first_and_the_earlier_id_no_longer_acts() {
    let mut world = usable();
    tick(&mut world, [show(1), show(2)]);
    assert!(
        matches!(
            fake(&mut world).jobs[..],
            [FakeJob::Open(..), FakeJob::Close(0), FakeJob::Open(..)]
        ),
        "{:?}",
        fake(&mut world).jobs
    );
    tick(&mut world, [hide(1)]);
    assert_eq!(closes(&mut world), [0], "the new one stays");
    open_part(&mut world, 0);
    open_part(&mut world, 1);
    let shown = report(2, TooltipProgress::Shown);
    assert_eq!(tick(&mut world, []), [shown]);
    assert_eq!(tick(&mut world, [hide(2), hide(2)]), []);
    assert_eq!(closes(&mut world), [0, 1]);
}

#[test]
fn a_hidden_one_keeps_its_receiver_until_the_result_arrives() {
    let mut world = usable();
    tick(&mut world, [show(1), hide(1)]);
    let part = Rc::clone(&fake(&mut world).parts[0]);
    tick(&mut world, []);
    assert_eq!(Rc::strong_count(&part), 3, "the receiver is still held");
    finish(&mut world, 0, Outcome::Dismissed);
    assert_eq!(tick(&mut world, []), []);
    assert_eq!(Rc::strong_count(&part), 2, "the receiver is dropped");
}

#[test]
fn the_opening_and_the_result_each_wake_the_next_tick() {
    let _guard = testing::lock();
    let mut world = usable();
    tick(&mut world, [show(1)]);
    open_part(&mut world, 0);
    testing::clear();
    tick(&mut world, []);
    assert!(testing::woken(), "opening");
    testing::clear();
    tick(&mut world, []);
    assert!(!testing::woken(), "nothing new");
    finish(&mut world, 0, Outcome::Dismissed);
    testing::clear();
    tick(&mut world, []);
    assert!(testing::woken(), "result");
}

#[test]
fn what_uses_the_foundation_is_attached_together() {
    let mut world = bare_world();
    super::super::attach(&mut world, None);
    assert!(world.contains_resource::<TooltipAvailability>());
    assert!(world.contains_resource::<BandCeiling>());
}

/// 本番の登録をした `Input` で、注文の取り出し → 配送 → 汲む系 → 報告の順に走る（見張りの後に走ることは組が決める）。
#[test]
fn orders_are_taken_before_the_pump_and_reports_follow_it() {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    world.insert_non_send(wintf::AppExit::new());
    areka_session::ghost_session::register_systems(world);
    crate::body_register::register_body(world);
    super::super::attach(world, None);

    world.run_schedule(Input);

    let schedules = world.resource::<Schedules>();
    let input = schedules.get(Input).unwrap();
    let ran = |wanted| {
        let mut systems = input.systems().unwrap();
        let (key, system) = systems.find(|(_, s)| s.system_type() == wanted).unwrap();
        (key, system.get_last_run().get())
    };
    let (take, taken) = ran(IntoSystem::into_system(take_orders).system_type());
    let in_slot = input
        .graph()
        .systems_in_set(InputSlot::AfterCharWatch.intern());
    assert!(in_slot.unwrap().contains(&take), "見張りの後の組に入る");
    let order = [
        taken,
        ran(IntoSystem::into_system(dispatch_pointer_events).system_type()).1,
        ran(IntoSystem::into_system(super::super::desk::pump).system_type()).1,
        ran(IntoSystem::into_system(wake_on_change).system_type()).1,
    ];
    assert!(order.is_sorted(), "{order:?}");
}
