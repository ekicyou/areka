use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use areka_actor::{ReplySender, reply_channel};
use areka_ghost::{BasewareRoot, GhostEntry};
use areka_input::{MouseWiring, RegionSource};
use areka_kanade::{ChangeOrigin, CloseReason, KanadeMsg, KanadeNotice, MarkedEnd, RaiseOutcome};
use areka_placement::seat::{GhostSeatIndex, forget_seat, in_seat_map};
use areka_runtime::call_cue::CallRequestRaw;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_call::{
    CallRequest, CallTarget, CallVerdict, CallerFace, request_ghost_call_with,
};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_switch::GhostSpec;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, boot_context, standard_script};
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;

struct Seat {
    id: GhostSeatId,
    _kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

struct Rig {
    world: World,
    seats: Vec<Seat>,
}

const ROOT: &str = r"C:\ghost-call-progress-tests";

fn ghost_dir(folder: &str) -> PathBuf {
    Path::new(ROOT).join("ghost").join(folder)
}

fn add_seat(world: &mut World, folder: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: format!("{folder}name"),
            sakura_name: format!("{folder}sakura"),
            ghost_dir: ghost_dir(folder),
            kanade: kanade_tx,
            notices,
            scopes: vec![0],
        },
    );
    Seat {
        id,
        _kanade: kanade,
        _notices: notice_tx,
    }
}

fn rig() -> Rig {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    world.insert_resource(boot_context(&BasewareRoot::new(PathBuf::from(ROOT)), "A"));
    let seats = vec![add_seat(&mut world, "A")];
    Rig { world, seats }
}

impl Rig {
    fn caller(&self) -> GhostSeatId {
        self.seats[0].id
    }

    fn plant(&mut self, gap: CallGap, copy: SwitchCopy) {
        let caller = self.caller();
        put_in_seat_map(
            &mut self.world,
            caller,
            CallInFlight {
                purpose: CallPurpose::Call,
                target: CallTarget {
                    dir: ghost_dir("X"),
                    folder: "X".into(),
                    name: "Xname".into(),
                    sakura_name: None,
                },
                caller: CallerFace {
                    folder: "A".into(),
                    name: "Aname".into(),
                    sakura_name: "Asakura".into(),
                    dir: ghost_dir("A"),
                },
                origin: ChangeOrigin::Automatic,
                gap,
                copy,
            },
        );
    }

    fn advance(
        &mut self,
    ) -> (
        Option<Result<GhostSeatId, &'static str>>,
        Vec<CapturedEvent>,
    ) {
        let caller = self.caller();
        capture(|| advance(&mut self.world, caller))
    }

    fn in_flight(&self) -> bool {
        in_seat_map::<CallInFlight>(&self.world, self.caller()).is_some()
    }

    fn seat_count(&self) -> usize {
        self.world
            .resource::<GhostSeatIndex>()
            .in_boot_order()
            .count()
    }
}

/// 台詞の切れ目の結果の置き方（送り口を握ったまま返す）。
#[derive(Clone, Copy, Debug)]
enum Gap {
    NotRaised,
    Pending,
    Reached,
    UserBreak,
    LeftClosing,
    LeftGhostChange,
    LeftNotSteady,
    NotSent,
    Overtaken,
}

fn gap(kind: Gap) -> (CallGap, Option<ReplySender<TalkGap>>) {
    let reply = |answer: Option<TalkGap>| {
        let (tx, rx) = reply_channel();
        match answer {
            Some(answer) => {
                let _ = tx.send(answer);
                (CallGap::Waiting(rx), None)
            }
            None => (CallGap::Waiting(rx), Some(tx)),
        }
    };
    let left = |reason| Some(TalkGap::Left { reason });
    match kind {
        Gap::NotRaised => (CallGap::NotRaised, None),
        Gap::Pending => reply(None),
        Gap::Reached => reply(Some(TalkGap::Reached {
            marked: Some(MarkedEnd::Completed),
            script: Some(r"\0呼ぶね\e".into()),
        })),
        Gap::UserBreak => reply(Some(TalkGap::CancelledByUser)),
        Gap::LeftClosing => reply(left(GapLeft::Closing)),
        Gap::LeftGhostChange => reply(left(GapLeft::GhostChange)),
        Gap::LeftNotSteady => reply(left(GapLeft::NotSteady)),
        Gap::NotSent => reply(Some(TalkGap::NotSent {
            outcome: RaiseOutcome::NotAllowed,
        })),
        Gap::Overtaken => {
            let (gap, tx) = reply(None);
            drop(tx);
            (gap, None)
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Copy {
    None,
    Running,
    Answered,
    Lost,
}

fn copy(kind: Copy) -> (SwitchCopy, Option<mpsc::Sender<PathBuf>>) {
    match kind {
        Copy::None => (SwitchCopy::None, None),
        Copy::Running => {
            let (tx, rx) = mpsc::channel();
            (SwitchCopy::Running(rx), Some(tx))
        }
        Copy::Answered => {
            let (tx, rx) = mpsc::channel();
            tx.send(PathBuf::from(r"C:\copied\X")).unwrap();
            (SwitchCopy::Running(rx), Some(tx))
        }
        Copy::Lost => {
            let (_, rx) = mpsc::channel();
            (SwitchCopy::Running(rx), None)
        }
    }
}

/// 1 回進めた結果の観測（待つ・取りやめの理由と記録の重さ・起こしにいったフォルダ）。
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Wait,
    Cancelled(&'static str, tracing::Level),
    BootTried(PathBuf, bool),
}

fn observe(g: Gap, c: Copy) -> Seen {
    let mut rig = rig();
    let (gap, _gap_tx) = gap(g);
    let (copy, _copy_tx) = copy(c);
    rig.plant(gap, copy);
    let (got, events) = rig.advance();
    let seen = match got {
        None => {
            assert!(rig.in_flight(), "{g:?}×{c:?}: 待つ間は控えが残る");
            assert!(events_named(&events, "ghost_call_cancelled").is_empty());
            return Seen::Wait;
        }
        Some(Ok(seat)) => panic!("{g:?}×{c:?}: 在りえないフォルダで席 {seat} が起きた"),
        Some(Err(reason)) => reason,
    };
    assert!(!rig.in_flight(), "{g:?}×{c:?}: 決まったら控えを外す");
    assert_eq!(rig.seat_count(), 1, "{g:?}×{c:?}: 席が増えない");
    if let [cancel] = events_named(&events, "ghost_call_cancelled").as_slice() {
        assert_eq!(cancel.field_str("reason"), Some(seen));
        return Seen::Cancelled(seen, cancel.level);
    }
    let failed = events_named(&events, "ghost_call_failed");
    assert_eq!(failed.len(), 1, "{g:?}×{c:?}: {events:?}");
    assert_eq!(seen, "not_found");
    Seen::BootTried(
        PathBuf::from(failed[0].field("dir").expect("dir")),
        !events_named(&events, "ghost_call_copy_lost").is_empty(),
    )
}

#[test]
fn talk_gap_results_by_copy_answers() {
    let warn = tracing::Level::WARN;
    let target = || ghost_dir("X");
    let copied = || PathBuf::from(r"C:\copied\X");
    let ready = |c: Copy| match c {
        Copy::None => Seen::BootTried(target(), false),
        Copy::Running => Seen::Wait,
        Copy::Answered => Seen::BootTried(copied(), false),
        Copy::Lost => Seen::BootTried(target(), true),
    };
    let cancel = |reason| move |_: Copy| Seen::Cancelled(reason, warn);
    let table: [(Gap, &dyn Fn(Copy) -> Seen); 9] = [
        (Gap::NotRaised, &ready),
        (Gap::Pending, &|_| Seen::Wait),
        (Gap::Reached, &ready),
        (Gap::UserBreak, &cancel("user_break")),
        (Gap::LeftClosing, &cancel("closing")),
        (Gap::LeftGhostChange, &cancel("ghost_change")),
        (Gap::LeftNotSteady, &cancel("not_steady")),
        (Gap::NotSent, &|_| {
            Seen::Cancelled("not_sent", tracing::Level::ERROR)
        }),
        (Gap::Overtaken, &cancel("gap_overtaken")),
    ];
    for (g, want) in table {
        for c in [Copy::None, Copy::Running, Copy::Answered, Copy::Lost] {
            assert_eq!(observe(g, c), want(c), "{g:?}×{c:?}");
        }
    }
}

#[test]
fn a_waiting_gap_keeps_the_copy_answer_for_the_next_tick() {
    let mut rig = rig();
    let (gap, gap_tx) = gap(Gap::Pending);
    let (copy, _copy_tx) = copy(Copy::Answered);
    rig.plant(gap, copy);
    assert_eq!(rig.advance().0, None);

    let _ = gap_tx.expect("送り口").send(TalkGap::Reached {
        marked: Some(MarkedEnd::NoTalk),
        script: None,
    });
    let (got, events) = rig.advance();
    assert_eq!(got, Some(Err("not_found")));
    let failed = events_named(&events, "ghost_call_failed");
    assert_eq!(failed[0].field("dir"), Some(r"C:\copied\X"));
}

#[test]
fn a_closing_caller_cancels_before_reading_the_gap() {
    let mut rig = rig();
    let caller = rig.caller();
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut rig.world,
        caller,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut rig.world, caller, 0);
    let (gap, _tx) = gap(Gap::Reached);
    rig.plant(gap, SwitchCopy::None);

    let (got, events) = rig.advance();
    assert_eq!(got, Some(Err("closing")));
    assert_eq!(
        events_named(&events, "ghost_call_cancelled")[0].field_str("reason"),
        Some("closing")
    );
    assert!(!rig.in_flight());
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

#[test]
fn a_dropped_gap_without_a_session_is_a_stopped_caller() {
    let mut rig = rig();
    let caller = rig.caller();
    let (gap, _) = gap(Gap::Overtaken);
    rig.plant(gap, SwitchCopy::None);
    let session = take_seat_session_for_test(&mut rig.world, caller);
    assert!(session.is_some());

    let (got, _) = rig.advance();
    assert_eq!(got, Some(Err("caller_stopped")));
    assert!(!rig.in_flight());
}

#[test]
fn a_ghost_running_by_boot_time_leaves_no_seat() {
    let mut rig = rig();
    let (gap, tx) = gap(Gap::Pending);
    rig.plant(gap, SwitchCopy::None);
    assert_eq!(rig.advance().0, None);
    let other = add_seat(&mut rig.world, "X");
    rig.seats.push(other);
    let _ = tx.expect("送り口").send(TalkGap::Reached {
        marked: Some(MarkedEnd::Completed),
        script: None,
    });

    let (got, events) = rig.advance();
    assert_eq!(got, Some(Err("running_in_other_seat")));
    assert_eq!(rig.seat_count(), 2, "席は A と先に起きた X だけ");
    assert_eq!(events_named(&events, "extra_seat_duplicate").len(), 1);
    assert_eq!(
        events_named(&events, "ghost_call_failed")[0].field_str("reason"),
        Some("running_in_other_seat")
    );
    assert!(!rig.in_flight());
}

#[test]
fn forgetting_the_caller_seat_and_the_app_end_drop_the_record() {
    let mut rig = rig();
    rig.world.init_resource::<Schedules>();
    register(&mut rig.world);
    let caller = rig.caller();
    rig.plant(CallGap::NotRaised, copy(Copy::Running).0);
    let (_, events) = capture(|| forget_seat(&mut rig.world, caller));
    assert_eq!(
        events_named(&events, "ghost_call_dropped")[0].field_str("reason"),
        Some("caller_gone")
    );
    assert!(!rig.in_flight());

    let mut rig = self::rig();
    rig.world.init_resource::<Schedules>();
    register(&mut rig.world);
    rig.plant(CallGap::NotRaised, copy(Copy::Running).0);
    let (_, events) = capture(|| drop(crate::exit_wait::begin_close(&mut rig.world)));
    assert_eq!(
        events_named(&events, "ghost_call_dropped")[0].field_str("reason"),
        Some("exit")
    );
    assert!(!rig.in_flight());
}

fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

fn on_ghost_called(rig: &SwitchRig, folder: &str) -> Vec<Vec<String>> {
    rig.calls(folder)
        .last()
        .into_iter()
        .flatten()
        .filter_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnGhostCalled" => {
                Some(references.clone())
            }
            _ => None,
        })
        .collect()
}

fn shut_down(rig: &mut SwitchRig, seat: GhostSeatId) -> bool {
    let Some(session) = take_seat_session_for_test(&mut rig.world, seat) else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    run_bounded_watching(
        "席のゴーストを降ろす",
        Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}

fn rig_with_a() -> (SwitchRig, GhostSeatId) {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| {
                standard_script(r"\0B\e").get("OnGhostCalled", Ok(Some(r"\0来たよ\e".into())))
            })),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = first_seat(&rig.world).expect("A の席");
    (rig, a)
}

fn b_entry(rig: &SwitchRig) -> GhostEntry {
    GhostEntry {
        dir: rig.root.ghost_dir("B"),
        root: rig.root.ghost_store(),
        identity: areka_ghost::Identity {
            folder: "B".into(),
            ..areka_ghost::Identity::default()
        },
        icon: None,
    }
}

/// 起こした B の `OnGhostCalled` の Reference と、B の席の控え。
fn called_b(rig: &mut SwitchRig, b: GhostSeatId) -> (Vec<Vec<String>>, bool) {
    assert!(
        rig.pump_until(|rig| !on_ghost_called(rig, "B").is_empty()),
        "B に OnGhostCalled が届かない: {:?}",
        rig.calls("B")
    );
    (
        on_ghost_called(rig, "B"),
        crate::seat_arrival::is_call_booting(&rig.world, b),
    )
}

#[test]
fn without_raise_event_and_copy_the_call_boots_within_the_same_system() {
    let (mut rig, a) = rig_with_a();
    let entries = vec![b_entry(&rig)];
    let req = CallRequest {
        ghost: GhostSpec::Folder("B".into()),
        raise_event: false,
        origin: ChangeOrigin::Manual,
    };
    let a_face = crate::seat_arrival::seat_face(&rig.world, a);
    let (verdict, events) =
        capture(|| request_ghost_call_with(&mut rig.world, a, req, |_| 0, |_| entries));
    let CallVerdict::Booted(b) = verdict else {
        panic!("同じ系の中で起きていない: {verdict:?} {events:?}");
    };
    assert_eq!(events_named(&events, "ghost_call_booted").len(), 1);
    assert!(in_seat_map::<CallInFlight>(&rig.world, a).is_none());
    let (refs, call_booting) = called_b(&mut rig, b);
    let down = (shut_down(&mut rig, b), shut_down(&mut rig, a));

    assert!(call_booting, "呼ばれた席の控え");
    assert_eq!(refs.len(), 1, "OnGhostCalled は 1 回");
    assert_eq!(
        refs[0][..3],
        [a_face.sakura_name, String::new(), a_face.name],
        "Ref1（台本）は空"
    );
    assert_eq!(down, (true, true));
}

#[test]
fn the_reached_gap_hands_its_script_to_on_ghost_called() {
    let (mut rig, a) = rig_with_a();
    let a_face = crate::seat_arrival::seat_face(&rig.world, a);
    let (reply, rx) = reply_channel();
    let _ = reply.send(TalkGap::Reached {
        marked: Some(MarkedEnd::Completed),
        script: Some(r"\0呼ぶね\e".into()),
    });
    put_in_seat_map(
        &mut rig.world,
        a,
        CallInFlight {
            purpose: CallPurpose::Call,
            target: CallTarget {
                dir: rig.root.ghost_dir("B"),
                folder: "B".into(),
                name: "B".into(),
                sakura_name: None,
            },
            caller: CallerFace {
                folder: "A".into(),
                name: a_face.name.clone(),
                sakura_name: a_face.sakura_name.clone(),
                dir: rig.root.ghost_dir("A"),
            },
            origin: ChangeOrigin::Automatic,
            gap: CallGap::Waiting(rx),
            copy: SwitchCopy::None,
        },
    );

    let (_, events) = capture(|| drain_call_requests(&mut rig.world));
    let booted_seat = events_named(&events, "ghost_call_booted").len();
    let b = crate::ghost_session::seat_running(&rig.world, "B", None).expect("B の席");
    let (refs, call_booting) = called_b(&mut rig, b);
    let down = (shut_down(&mut rig, b), shut_down(&mut rig, a));

    assert_eq!(booted_seat, 1);
    assert!(call_booting);
    assert_eq!(
        refs,
        vec![vec![
            a_face.sakura_name,
            r"\0呼ぶね\e".to_owned(),
            a_face.name,
            std::path::absolute(rig.root.ghost_dir("A"))
                .unwrap()
                .display()
                .to_string(),
            String::new(),
            String::new(),
            String::new(),
            refs[0][7].clone(),
        ]]
    );
    assert_eq!(down, (true, true));
}

#[test]
fn a_script_call_request_boots_the_called_seat_within_the_same_system() {
    let (mut rig, a) = rig_with_a();
    let entries = vec![b_entry(&rig)];
    let (tx, rx) = mpsc::channel();
    put_in_seat_map(&mut rig.world, a, CallRx(rx));
    tx.send(CallRequestRaw {
        name: "B".into(),
        raise_event: false,
    })
    .unwrap();

    let ((), events) = capture(|| {
        drain_call_requests_with(&mut rig.world, |_| entries.clone());
    });
    let b = crate::ghost_session::seat_running(&rig.world, "B", None);
    let requested: Vec<_> = events_named(&events, "ghost_call_requested")
        .iter()
        .map(|e| e.field_str("origin"))
        .collect();
    let booted_events = events_named(&events, "ghost_call_booted").len();
    let down = (
        b.is_none_or(|b| shut_down(&mut rig, b)),
        shut_down(&mut rig, a),
    );

    assert!(b.is_some(), "同じ系の中で B が起きていない: {events:?}");
    assert_eq!(requested, vec![Some("automatic")]);
    assert_eq!(booted_events, 1);
    assert_eq!(down, (true, true));
}

#[test]
fn the_call_tag_in_a_script_reaches_the_entry_and_boots_the_called_ghost() {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\![call,ghost,B]\e"))),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| {
                standard_script(r"\0B\e").get("OnGhostCalled", Ok(None))
            })),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    let a = first_seat(&rig.world).expect("A の席");
    let steady = rig.wait_steady();
    let (reached, events) = capture(|| {
        rig.pump_talking_until(|rig| {
            crate::ghost_session::seat_running(&rig.world, "B", None).is_some()
        })
    });
    let b = crate::ghost_session::seat_running(&rig.world, "B", None);
    let origins: Vec<_> = events_named(&events, "ghost_call_requested")
        .iter()
        .map(|e| (e.field_str("origin"), e.field("raise_event")))
        .collect();
    let down = (
        b.is_none_or(|b| shut_down(&mut rig, b)),
        shut_down(&mut rig, a),
    );

    assert_eq!(
        (steady, reached, origins, down),
        (
            true,
            true,
            vec![(Some("automatic"), Some("false"))],
            (true, true)
        ),
        "{events:?}"
    );
}
