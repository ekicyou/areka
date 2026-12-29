//! 同じゴーストを 2 つの席で起こさない判定の、2 席の競合の決定論テスト。
//!
//! 席 A の切り替え先 C の受け付けの後・起こす前に、席 B が C への切り替え・C の呼び出し・既定への戻しを受け付ける。
//! 起こす順は偽の SHIORI の栓（[`Stall`]）か切り替えの間の待ち（印 [`BootHold`]）で決め、時刻では決めない。

use areka_interface::layer_notice::{LayerNotice, subscribe};
use areka_interface::marks::{BootHold, BootHoldFor};
use areka_interface::seat_ghost::seat_ghost;
use std::path::Path;

use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::same_folder_name;
use areka_kanade::ChangeOrigin;
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_runtime::spine::{Progress, ScriptedShioriBackendBuilder, wait_until};
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::SampleRoot;
use wintf::ecs::Input;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::stop_tests::{boot_pair, booted, finish, route, seats};
use super::*;
use crate::body_systems::{BodySystems, NO_BODY};
use crate::ghost_call::{CallInFlight, CallRequest, CallVerdict, request_ghost_call};
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_switch::{
    GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch, resume_between, switch_in_flight,
};
use crate::ghost_switch_test_support::{FakeShiori, RigSample, Stall, SwitchRig, standard_script};

const X: &str = "C";
const FAILING: &str = "F";

/// どの席にも届きうる GET（切り替え・呼び出し・周りへの知らせ・終わりの握手）。
const ANSWERED: [&str; 10] = [
    "OnGhostChanging",
    "OnGhostChanged",
    "OnGhostCalling",
    "OnGhostCalled",
    "OnGhostCallComplete",
    "OnOtherGhostBooted",
    "OnOtherGhostChanged",
    "OnOtherGhostClosed",
    "OnCloseAll",
    "OnClose",
];

fn script(folder: &str) -> Box<dyn Fn() -> ScriptedShioriBackendBuilder> {
    let on_boot = format!(r"\0{folder}\e");
    Box::new(move || {
        ANSWERED
            .iter()
            .fold(standard_script(&on_boot), |script, id| {
                (0..3).fold(script, |script, _| script.get(*id, Ok(None)))
            })
    })
}

fn ghost(folder: &str) -> FakeShiori {
    FakeShiori::Scripted(script(folder))
}

fn stalled(folder: &str, stall: &Stall) -> FakeShiori {
    FakeShiori::ScriptedStalled(script(folder), stall.clone())
}

/// A・B・切り替え先 C・既定と、起こすと結線が成立しない F を目録に持つ足場。
fn rig_on(body: BodySystems, a: FakeShiori, b: FakeShiori) -> SwitchRig {
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let mut rig = SwitchRig::with(
        RigSample::of(sample),
        body,
        vec![
            ("A", a),
            ("B", b),
            (X, ghost(X)),
            (DEFAULT_GHOST_FOLDER, ghost(DEFAULT_GHOST_FOLDER)),
            (FAILING, FakeShiori::WiringFail),
        ],
    );
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.add_ghost_copy(X);
    rig.add_ghost_copy(FAILING);
    rig
}

/// A を起動の席、B を 2 体目として起こし、B が起きるまで回す。
fn pair(rig: &mut SwitchRig) -> (GhostSeatId, GhostSeatId) {
    let (a, b) = boot_pair(rig, "A", "B");
    let mut peak = 0;
    assert!(pump(rig, &mut peak, |rig| booted(rig, "B")), "B が起きない");
    (a, b)
}

fn folder_of(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `folder` のゴーストが動いている席（起きた順）。
fn holders(rig: &SwitchRig, folder: &str) -> Vec<GhostSeatId> {
    seats(rig)
        .into_iter()
        .filter(|seat| {
            seat_ghost(&rig.world, *seat)
                .is_some_and(|s| same_folder_name(&folder_of(s.ghost_dir()), folder))
        })
        .collect()
}

/// 同じゴーストが動いている席の数の最大（2 以上なら二重起動）。
fn most_seats_on_one_ghost(rig: &SwitchRig) -> usize {
    let folders: Vec<String> = seats(rig)
        .into_iter()
        .filter_map(|seat| seat_ghost(&rig.world, seat).map(|s| folder_of(s.ghost_dir())))
        .collect();
    folders
        .iter()
        .map(|f| folders.iter().filter(|g| same_folder_name(f, g)).count())
        .max()
        .unwrap_or(0)
}

/// 全部の席の台詞を進め、知らせと入力の段を回して `done` まで待つ。巡ごとに [`most_seats_on_one_ghost`] の最大を `peak` に残す。
#[track_caller]
pub(super) fn pump(
    rig: &mut SwitchRig,
    peak: &mut usize,
    mut done: impl FnMut(&SwitchRig) -> bool,
) -> bool {
    let probe = rig.progress_probe();
    let what = format!("{}", std::panic::Location::caller());
    let mut clock = dola::now();
    let result = wait_until(&what, Progress::Count(&probe), || {
        clock = clock + dola::TimeSpan::from_millis(100);
        for seat in seats(rig) {
            if let Some(dispatcher) = seat_ghost(&rig.world, seat).and_then(|s| s.dispatcher()) {
                let _ = dispatcher.send(DispatcherMsg::Tick { now: clock });
            }
        }
        route(&mut rig.world);
        rig.world.run_schedule(Input);
        *peak = (*peak).max(most_seats_on_one_ghost(rig));
        done(rig)
    });
    if let Err(failure) = &result {
        eprintln!("{failure}");
    }
    result.is_ok()
}

fn switch(
    rig: &mut SwitchRig,
    seat: GhostSeatId,
    folder: &str,
    raise_event: bool,
) -> SwitchVerdict {
    request_ghost_switch(
        &mut rig.world,
        seat,
        SwitchRequest {
            ghost: GhostSpec::Folder(folder.to_owned()),
            raise_event,
            origin: ChangeOrigin::Automatic,
            boot_event: None,
        },
    )
}

pub(super) fn call(
    rig: &mut SwitchRig,
    caller: GhostSeatId,
    folder: &str,
    raise_event: bool,
) -> CallVerdict {
    request_ghost_call(
        &mut rig.world,
        caller,
        CallRequest {
            ghost: GhostSpec::Folder(folder.to_owned()),
            raise_event,
            origin: ChangeOrigin::Automatic,
        },
    )
}

/// 切り替えが終わり、席が `folder` のゴーストで動いている。
fn settled_on(rig: &SwitchRig, seat: GhostSeatId, folder: &str) -> bool {
    switch_in_flight(&rig.world, seat).is_none() && holders(rig, folder) == [seat]
}

/// 起こす時点の二重の断り（warn・理由 `running_in_other_seat`）の (席・ゴースト・動いている席)。
fn boot_refusals(events: &[CapturedEvent]) -> Vec<(String, String, String)> {
    events
        .iter()
        .filter(|e| {
            e.field_str("event") == Some("ghost_switch_boot_refused")
                && e.field_str("reason") == Some("running_in_other_seat")
                && e.level == tracing::Level::WARN
        })
        .map(|e| {
            (
                e.field("seat").unwrap_or_default().to_owned(),
                e.field("ghost").unwrap_or_default().to_owned(),
                e.field("other_seat").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

fn refusal(seat: GhostSeatId, folder: &str, other: GhostSeatId) -> Vec<(String, String, String)> {
    vec![(seat.to_string(), folder.to_owned(), other.to_string())]
}

pub(super) fn count(events: &[CapturedEvent], name: &str) -> usize {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .count()
}

/// A と B が続けて C への切り替えを受け付け、先に起こした方が C を持ち、後の方は起こす時点で断られて既定へ 1 回戻る
/// （既定もほかの席で動いていれば席を降ろす）。どの巡でも C を 2 席が持たず、決着の後は先回りの断りが効く。
#[test]
fn of_two_switches_to_one_ghost_the_first_booted_keeps_it_and_the_later_is_refused_at_boot() {
    for (a_first, default_elsewhere) in [(true, false), (false, false), (true, true), (false, true)]
    {
        let label = format!("A が先: {a_first}・既定がほかの席: {default_elsewhere}");
        let (stall_a, stall_b) = (Stall::at("OnGhostChanging"), Stall::at("OnGhostChanging"));
        let mut rig = rig_on(NO_BODY, stalled("A", &stall_a), stalled("B", &stall_b));
        let (a, b) = pair(&mut rig);
        let mut peak = 0;
        let d = default_elsewhere.then(|| {
            let dir = rig.root.ghost_dir(DEFAULT_GHOST_FOLDER);
            let d = boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::Startup)
                .expect("既定を 3 体目として起こす");
            assert!(
                pump(&mut rig, &mut peak, |rig| booted(rig, DEFAULT_GHOST_FOLDER)),
                "{label}: 既定が起きない"
            );
            d
        });
        let (first, second, first_stall, second_stall) = if a_first {
            (a, b, &stall_a, &stall_b)
        } else {
            (b, a, &stall_b, &stall_a)
        };

        let (race, events) = capture(|| {
            let verdicts = (switch(&mut rig, a, X, true), switch(&mut rig, b, X, true));
            first_stall.release();
            assert!(
                pump(&mut rig, &mut peak, |rig| settled_on(rig, first, X)),
                "{label}: 先の席が C へ切り替わらない"
            );
            let second_pending = switch_in_flight(&rig.world, second).is_some();
            second_stall.release();
            assert!(
                pump(&mut rig, &mut peak, |rig| if default_elsewhere {
                    !seats(rig).contains(&second)
                } else {
                    settled_on(rig, second, DEFAULT_GHOST_FOLDER)
                }),
                "{label}: 後の席が決着しない"
            );
            (verdicts, second_pending)
        });
        let early = (!default_elsewhere).then(|| {
            (
                switch(&mut rig, second, X, false),
                call(&mut rig, second, X, false),
            )
        });
        let observed = (
            race,
            peak,
            holders(&rig, X),
            boot_refusals(&events),
            count(&events, "ghost_switch_default_elsewhere"),
            seats(&rig),
            rig.calls(DEFAULT_GHOST_FOLDER).len(),
            rig.exit_requested(),
            early,
        );
        finish(&mut rig);

        let (left, defaults) = match d {
            Some(d) => (vec![first, d], 1),
            None => (vec![a, b], 0),
        };
        assert_eq!(
            observed,
            (
                ((SwitchVerdict::Accepted, SwitchVerdict::Accepted), true),
                1,
                vec![first],
                refusal(second, X, first),
                defaults,
                left,
                1,
                false,
                (!default_elsewhere).then_some((
                    SwitchVerdict::RunningInOtherSeat { seat: first },
                    CallVerdict::RunningInOtherSeat { seat: first },
                )),
            ),
            "{label}: ((受理, 後の席が待っていた), C を持つ席の最大, C の席, 起こす時点の断り, 既定がほかに居る, \
             残った席, 既定を起こした回数, 終了の指示, 決着の後の切り替えと呼び出しの断り): {events:?}"
        );
    }
}

/// A の C への切り替えの受け付けの後に B が C を呼んで先に起こすと、A は起こす時点で断られて既定へ戻り、呼ばれた席が C を持つ。
#[test]
fn a_call_booting_first_makes_the_pending_switch_fall_back_to_the_default() {
    let stall_a = Stall::at("OnGhostChanging");
    let mut rig = rig_on(NO_BODY, stalled("A", &stall_a), ghost("B"));
    let (a, b) = pair(&mut rig);
    let mut peak = 0;

    let (race, events) = capture(|| {
        let switched = switch(&mut rig, a, X, true);
        let called = call(&mut rig, b, X, false);
        peak = peak.max(most_seats_on_one_ghost(&rig));
        stall_a.release();
        assert!(
            pump(&mut rig, &mut peak, |rig| settled_on(
                rig,
                a,
                DEFAULT_GHOST_FOLDER
            )),
            "A が既定へ戻らない"
        );
        (switched, called)
    });
    let observed = (
        peak,
        holders(&rig, X),
        boot_refusals(&events),
        seats(&rig).len(),
        rig.calls(DEFAULT_GHOST_FOLDER).len(),
        rig.exit_requested(),
    );
    finish(&mut rig);

    let CallVerdict::Booted(c) = race.1 else {
        panic!("呼び出しが同じ系の中で起きない: {race:?} {events:?}");
    };
    assert_eq!(race.0, SwitchVerdict::Accepted);
    assert_eq!(
        observed,
        (1, vec![c], refusal(a, X, c), 3, 1, false),
        "(C を持つ席の最大, C の席, 起こす時点の断り, 席の数, 既定を起こした回数, 終了の指示): {events:?}"
    );
}

/// A の C への切り替えの受け付けの後に B が C を `OnGhostCalling` つきで呼び、A が先に C を起こすと、
/// B の呼び出しは起こす時点で断られて席を残さず、B は動き続ける。
#[test]
fn a_switch_booting_first_makes_the_pending_call_leave_no_seat() {
    let stall_b = Stall::at("OnGhostCalling");
    let mut rig = rig_on(NO_BODY, ghost("A"), stalled("B", &stall_b));
    let (a, b) = pair(&mut rig);
    let mut peak = 0;

    let (race, events) = capture(|| {
        let verdicts = (switch(&mut rig, a, X, false), call(&mut rig, b, X, true));
        assert!(
            pump(&mut rig, &mut peak, |rig| settled_on(rig, a, X)),
            "A が C へ切り替わらない"
        );
        let call_pending = in_seat_map::<CallInFlight>(&rig.world, b).is_some();
        stall_b.release();
        assert!(
            pump(&mut rig, &mut peak, |rig| in_seat_map::<CallInFlight>(
                &rig.world, b
            )
            .is_none()),
            "B の呼び出しが決着しない"
        );
        (verdicts, call_pending)
    });
    let failed: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_call_failed"))
        .map(|e| e.field_str("reason").map(str::to_owned))
        .collect();
    let observed = (
        race,
        peak,
        holders(&rig, X),
        failed,
        count(&events, "extra_seat_duplicate"),
        seats(&rig),
        holders(&rig, "B"),
        rig.exit_requested(),
    );
    finish(&mut rig);

    assert_eq!(
        observed,
        (
            ((SwitchVerdict::Accepted, CallVerdict::Accepted), true),
            1,
            vec![a],
            vec![Some("running_in_other_seat".to_owned())],
            1,
            vec![a, b],
            vec![b],
            false,
        ),
        "((受理, 呼び出しが待っていた), C を持つ席の最大, C の席, 呼べなかった理由, 2 体目の断り, 残った席, \
         B が動く, 終了の指示): {events:?}"
    );
}

/// A の既定への切り替えと、B の切り替え先の失敗からの既定への戻しが重なる。先に既定を起こした方が既定を持ち、
/// 後の方は席を降ろす（切り替え先が既定そのものなら起こす時点で断られて致命の道へ・戻しなら戻す前の確かめで）。
#[test]
fn a_switch_to_the_default_and_a_return_to_the_default_leave_the_default_on_one_seat() {
    for a_first in [true, false] {
        let (stall_a, stall_b) = (Stall::at("OnGhostChanging"), Stall::at("OnGhostChanging"));
        let mut rig = rig_on(NO_BODY, stalled("A", &stall_a), stalled("B", &stall_b));
        let (a, b) = pair(&mut rig);
        let mut peak = 0;
        let (first, second, first_stall, second_stall) = if a_first {
            (a, b, &stall_a, &stall_b)
        } else {
            (b, a, &stall_b, &stall_a)
        };

        let (race, events) = capture(|| {
            let verdicts = (
                switch(&mut rig, a, DEFAULT_GHOST_FOLDER, true),
                switch(&mut rig, b, FAILING, true),
            );
            first_stall.release();
            assert!(
                pump(&mut rig, &mut peak, |rig| settled_on(
                    rig,
                    first,
                    DEFAULT_GHOST_FOLDER
                )),
                "A が先: {a_first}: 先の席が既定で動かない"
            );
            let second_pending = switch_in_flight(&rig.world, second).is_some();
            second_stall.release();
            assert!(
                pump(&mut rig, &mut peak, |rig| !seats(rig).contains(&second)),
                "A が先: {a_first}: 後の席が降りない"
            );
            (verdicts, second_pending)
        });
        let observed = (
            race,
            peak,
            holders(&rig, DEFAULT_GHOST_FOLDER),
            boot_refusals(&events),
            count(&events, "ghost_switch_default_elsewhere"),
            count(&events, "ghost_switch_fatal"),
            seats(&rig),
            rig.calls(DEFAULT_GHOST_FOLDER).len(),
            rig.exit_requested(),
        );
        finish(&mut rig);

        let (refusals, elsewhere, fatal) = if a_first {
            (Vec::new(), 1, 0)
        } else {
            (refusal(a, DEFAULT_GHOST_FOLDER, b), 0, 1)
        };
        assert_eq!(
            observed,
            (
                ((SwitchVerdict::Accepted, SwitchVerdict::Accepted), true),
                1,
                vec![first],
                refusals,
                elsewhere,
                fatal,
                vec![first],
                1,
                false,
            ),
            "A が先: {a_first}: ((受理, 後の席が待っていた), 既定を持つ席の最大, 既定の席, 起こす時点の断り, \
             既定がほかに居る, 致命, 残った席, 既定を起こした回数, 終了の指示): {events:?}"
        );
    }
}

/// A の C への切り替えが降ろした後の待ちで止まっている間に B が C を呼んで起こすと、待ちを解いた A は起こす時点で
/// 断られて既定へ戻る。
#[test]
fn a_held_switch_whose_target_was_called_meanwhile_falls_back_when_resumed() {
    let mut rig = rig_on(NO_BODY, ghost("A"), ghost("B"));
    let (a, b) = pair(&mut rig);
    hold_switch_to_x(&mut rig, a);
    let mut peak = 0;

    let (race, events) = capture(|| {
        let switched = switch(&mut rig, a, X, false);
        assert!(
            pump(&mut rig, &mut peak, |rig| {
                switch_in_flight(&rig.world, a).is_some()
                    && rig.world.non_send::<GhostSeats>().get(a).is_none()
            }),
            "A が降ろした後の待ちに入らない"
        );
        let called = call(&mut rig, b, X, false);
        peak = peak.max(most_seats_on_one_ghost(&rig));
        resume_between(&mut rig.world);
        assert!(
            pump(&mut rig, &mut peak, |rig| settled_on(
                rig,
                a,
                DEFAULT_GHOST_FOLDER
            )),
            "A が既定へ戻らない"
        );
        (switched, called)
    });
    let observed = (
        peak,
        holders(&rig, X),
        boot_refusals(&events),
        seats(&rig).len(),
        rig.exit_requested(),
    );
    finish(&mut rig);

    let CallVerdict::Booted(c) = race.1 else {
        panic!("呼び出しが同じ系の中で起きない: {race:?} {events:?}");
    };
    assert_eq!(race.0, SwitchVerdict::Accepted);
    assert_eq!(
        observed,
        (1, vec![c], refusal(a, X, c), 3, false),
        "(C を持つ席の最大, C の席, 起こす時点の断り, 席の数, 終了の指示): {events:?}"
    );
}

/// 席 `seat` の C への切り替えを、降ろした後に待たせる印を立てる。
fn hold_switch_to_x(rig: &mut SwitchRig, seat: GhostSeatId) {
    rig.world.insert_resource(BootHold(Some(BootHoldFor {
        folder: X.to_owned(),
        seat: Some(seat),
    })));
}

/// 待たせる印は A の C への切り替えを指していて、A はまだ送り出しの握手の途中。先に降ろし終えた B の切り替えは
/// 待たせず、知らせも送らずにその場で起こす。その後で A が降ろし終えると、A だけを待たせて知らせを 1 件送る。
#[test]
fn another_seat_that_goes_down_first_is_not_held_for_the_asking_seat() {
    let stall_a = Stall::at("OnGhostChanging");
    let mut rig = rig_on(NO_BODY, stalled("A", &stall_a), ghost("B"));
    let (a, b) = pair(&mut rig);
    hold_switch_to_x(&mut rig, a);
    let inbox = subscribe(&mut rig.world);
    let told = || -> Vec<GhostSeatId> {
        inbox
            .try_iter()
            .filter_map(|notice| match notice {
                LayerNotice::SwitchBootHeld { seat } => Some(seat),
                _ => None,
            })
            .collect()
    };
    let mut peak = 0;

    let switched_a = switch(&mut rig, a, X, true);
    let switched_b = switch(&mut rig, b, DEFAULT_GHOST_FOLDER, false);
    let b_settled = pump(&mut rig, &mut peak, |rig| {
        settled_on(rig, b, DEFAULT_GHOST_FOLDER)
    });
    let a_pending = switch_in_flight(&rig.world, a).is_some();
    let told_for_b = told();

    stall_a.release();
    let a_down = pump(&mut rig, &mut peak, |rig| {
        rig.world.non_send::<GhostSeats>().get(a).is_none()
    });
    let told_for_a = told();
    resume_between(&mut rig.world);
    let a_settled = pump(&mut rig, &mut peak, |rig| settled_on(rig, a, X));
    finish(&mut rig);

    assert_eq!(
        (switched_b, b_settled, a_pending, told_for_b),
        (SwitchVerdict::Accepted, true, true, vec![]),
        "(B の受理, B が既定で定常, A の予約が在る, 待たせた知らせ)"
    );
    assert_eq!(
        (switched_a, a_down, told_for_a, a_settled),
        (SwitchVerdict::Accepted, true, vec![a], true),
        "(A の受理, A が降りた, 待たせた知らせ, A が C で定常)"
    );
}

/// A の切り替えが降ろした後の待ちで止まっている間に B が切り替えても、B はその場で起き、待ちを解いた A も起きる。
#[test]
fn a_held_switch_survives_another_seats_switch() {
    let mut rig = rig_on(NO_BODY, ghost("A"), ghost("B"));
    let (a, b) = pair(&mut rig);
    hold_switch_to_x(&mut rig, a);
    let mut peak = 0;

    let (settled, events) = capture(|| {
        let switched_a = switch(&mut rig, a, X, false);
        assert!(
            pump(&mut rig, &mut peak, |rig| {
                switch_in_flight(&rig.world, a).is_some()
                    && rig.world.non_send::<GhostSeats>().get(a).is_none()
            }),
            "A が降ろした後の待ちに入らない"
        );
        let switched_b = switch(&mut rig, b, DEFAULT_GHOST_FOLDER, false);
        let b_settled = pump(&mut rig, &mut peak, |rig| {
            settled_on(rig, b, DEFAULT_GHOST_FOLDER)
        });
        resume_between(&mut rig.world);
        let a_settled = pump(&mut rig, &mut peak, |rig| settled_on(rig, a, X));
        (switched_a, switched_b, b_settled, a_settled)
    });
    let no_hold = count(&events, "ghost_switch_no_hold");
    let exit = rig.exit_requested();
    finish(&mut rig);

    assert_eq!(
        (settled, no_hold, exit),
        (
            (SwitchVerdict::Accepted, SwitchVerdict::Accepted, true, true),
            0,
            false
        ),
        "((A の受理, B の受理, B が既定で定常, A が C で定常), 待ち無しの記録, 終了の指示): {events:?}"
    );
}

/// 1 体だけのとき、切り替えも切り替え先の失敗からの既定への戻しも、二重の断りを通らずに今のとおり進む。
#[test]
fn with_one_seat_a_switch_and_a_return_to_the_default_refuse_nothing() {
    let mut rig = rig_on(NO_BODY, ghost("A"), ghost("B"));
    rig.boot("A");
    let mut peak = 0;
    assert!(
        pump(&mut rig, &mut peak, |rig| booted(rig, "A")),
        "A が起きない"
    );
    let a = seats(&rig)[0];

    let (verdicts, events) = capture(|| {
        let to_x = switch(&mut rig, a, X, false);
        assert!(
            pump(&mut rig, &mut peak, |rig| settled_on(rig, a, X)),
            "C へ切り替わらない"
        );
        let to_failing = switch(&mut rig, a, FAILING, false);
        assert!(
            pump(&mut rig, &mut peak, |rig| settled_on(
                rig,
                a,
                DEFAULT_GHOST_FOLDER
            )),
            "既定へ戻らない"
        );
        (to_x, to_failing)
    });
    let observed = (
        verdicts,
        boot_refusals(&events).len(),
        count(&events, "extra_seat_duplicate"),
        count(&events, "ghost_switch_default_elsewhere"),
        count(&events, "ghost_switch_boot_failed"),
        seats(&rig),
        rig.calls(DEFAULT_GHOST_FOLDER).len(),
        rig.exit_requested(),
    );
    finish(&mut rig);

    assert_eq!(
        observed,
        (
            (SwitchVerdict::Accepted, SwitchVerdict::Accepted),
            0,
            0,
            0,
            1,
            vec![a],
            1,
            false,
        ),
        "(受理, 起こす時点の断り, 2 体目の断り, 既定がほかに居る, 起こせなかった回数, 席, 既定を起こした回数, \
         終了の指示): {events:?}"
    );
}
