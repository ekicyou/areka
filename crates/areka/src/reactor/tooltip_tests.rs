//! ツールチップの口の決定論テスト。土台は代役を使い、窓は出さない。

use super::*;
use areka_input::tooltip_port::TooltipRect;
use areka_reactor::{StartFailure, UnavailableReason};
use log_capture_kit::capture;
use tracing::Level;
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

fn world(state: FoundationState) -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(&mut world);
    world.insert_non_send(FakeFoundation {
        state,
        parts: Vec::new(),
        jobs: Vec::new(),
    });
    world
}

fn usable() -> World {
    world(FoundationState::Usable)
}

fn port(world: &World) -> TooltipPort {
    *world
        .get_resource::<TooltipPort>()
        .expect("the port is installed")
}

fn fake(world: &mut World) -> Mut<'_, FakeFoundation> {
    world.non_send_mut::<FakeFoundation>()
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

fn show_one(world: &mut World) -> TooltipId {
    (port(world).show)(world, request("頭"))
}

fn progress_of(world: &mut World, id: TooltipId) -> TooltipProgress {
    (port(world).progress)(world, id)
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
fn ready_answers_each_foundation_state() {
    let reason = UnavailableReason::RuntimeMissing;
    for (state, answer) in [
        (FoundationState::Usable, TooltipReady::Ready),
        (FoundationState::Starting, TooltipReady::Starting),
        (
            FoundationState::Unavailable(reason),
            TooltipReady::Unavailable("RuntimeMissing".into()),
        ),
        (
            FoundationState::Stopped,
            TooltipReady::Unavailable("Stopped".into()),
        ),
    ] {
        let mut world = world(state.clone());
        assert_eq!((port(&world).ready)(&mut world), answer, "{state:?}");
    }
}

#[test]
fn a_world_whose_foundation_was_taken_out_answers_unavailable() {
    let mut world = usable();
    world.remove_non_send::<FakeFoundation>();
    assert_eq!(
        (port(&world).ready)(&mut world),
        TooltipReady::Unavailable("Stopped".into())
    );
}

#[test]
fn each_reason_for_being_unusable_is_warned_once() {
    let mut world = usable();
    let missing = FoundationState::Unavailable(UnavailableReason::RuntimeMissing);
    let failed =
        FoundationState::Unavailable(UnavailableReason::StartFailed(StartFailure::TimedOut));
    let ((), events) = capture(|| {
        for state in [
            &FoundationState::Usable,
            &FoundationState::Starting,
            &missing,
            &missing,
            &failed,
            &missing,
            &failed,
        ] {
            fake(&mut world).state = state.clone();
            (port(&world).ready)(&mut world);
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
fn show_sends_the_text_the_point_and_the_avoided_range_as_they_are() {
    let mut world = usable();
    show_one(&mut world);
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
        let id = show_one(&mut world);
        let failed = TooltipProgress::Failed(reason.into());
        assert_eq!(progress_of(&mut world, id), failed);
        fake(&mut world).state = FoundationState::Usable;
        assert_eq!(progress_of(&mut world, id), failed);
        assert!(fake(&mut world).jobs.is_empty(), "{reason}");
    }
}

#[test]
fn progress_goes_from_opening_to_shown_to_closed_and_repeats_its_answer() {
    let mut world = usable();
    let id = show_one(&mut world);
    assert_eq!(progress_of(&mut world, id), TooltipProgress::Opening);
    open_part(&mut world, 0);
    assert_eq!(progress_of(&mut world, id), TooltipProgress::Shown);
    finish(&mut world, 0, Outcome::Dismissed);
    for _ in 0..3 {
        assert_eq!(progress_of(&mut world, id), TooltipProgress::Closed);
    }
    (port(&world).hide)(&mut world, id);
    assert!(
        closes(&mut world).is_empty(),
        "nothing is left to close after it closed by itself"
    );
}

#[test]
fn a_failed_result_keeps_its_reason_however_often_it_is_read() {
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
        let id = show_one(&mut world);
        finish(&mut world, 0, outcome);
        for _ in 0..3 {
            assert_eq!(
                progress_of(&mut world, id),
                TooltipProgress::Failed(reason.into())
            );
        }
    }
}

#[test]
fn a_new_request_closes_the_previous_one_first_and_the_earlier_id_no_longer_acts() {
    let mut world = usable();
    let first = show_one(&mut world);
    let second = (port(&world).show)(&mut world, request("手"));
    assert_ne!(first, second);
    assert!(
        matches!(
            fake(&mut world).jobs[..],
            [FakeJob::Open(..), FakeJob::Close(0), FakeJob::Open(..)]
        ),
        "{:?}",
        fake(&mut world).jobs
    );
    (port(&world).hide)(&mut world, first);
    assert_eq!(closes(&mut world), [0], "the new one stays");
    open_part(&mut world, 1);
    assert_eq!(progress_of(&mut world, first), TooltipProgress::Closed);
    assert_eq!(progress_of(&mut world, second), TooltipProgress::Shown);
    (port(&world).hide)(&mut world, second);
    (port(&world).hide)(&mut world, second);
    assert_eq!(closes(&mut world), [0, 1]);
    assert_eq!(progress_of(&mut world, second), TooltipProgress::Closed);
}

#[test]
fn a_hidden_one_keeps_its_receiver_until_the_result_arrives() {
    let mut world = usable();
    let id = show_one(&mut world);
    (port(&world).hide)(&mut world, id);
    let part = Rc::clone(&fake(&mut world).parts[0]);
    world.run_schedule(Input);
    assert_eq!(Rc::strong_count(&part), 3, "the receiver is still held");
    finish(&mut world, 0, Outcome::Dismissed);
    world.run_schedule(Input);
    assert_eq!(Rc::strong_count(&part), 2, "the receiver is dropped");
}

#[test]
fn the_opening_and_the_result_each_wake_the_next_tick() {
    let _guard = testing::lock();
    let mut world = usable();
    show_one(&mut world);
    open_part(&mut world, 0);
    testing::clear();
    world.run_schedule(Input);
    assert!(testing::woken(), "opening");
    testing::clear();
    world.run_schedule(Input);
    assert!(!testing::woken(), "nothing new");
    finish(&mut world, 0, Outcome::Dismissed);
    testing::clear();
    world.run_schedule(Input);
    assert!(testing::woken(), "result");
}

#[test]
fn what_uses_the_foundation_is_attached_with_the_port() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    super::super::attach(&mut world, None);
    assert!(world.contains_resource::<TooltipPort>());
    assert!(world.contains_resource::<BandCeiling>());
}
