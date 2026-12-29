//! トークの完了を待つ操作が、持っている台本と待ち合わずに進むことのテスト（操作ごとに 1 本）。

use areka_interface::seat_ghost::{seat_ghost, seat_kanade};
use std::panic::Location;
use std::time::Duration;

use areka_ghost::Admission;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_interface::marks::BusyMarks;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_kanade::{ChangeOrigin, KanadeMsg, KanadeNotice};
use areka_placement::seat::{in_seat_map, put_in_seat_map};
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use areka_runtime::spine::{Progress, RecordedCall, wait_until};
use areka_talk::{StartKind, StartTalk, TalkId};
use dola::TimeSpan;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::Input;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::director::tests::{Now, clock, play_out, set, tick};
use super::enter_tests::{board, boot_extra, named, status};
use super::gate::tests::{admit_at, some, start};
use super::*;
use crate::ghost_call::{CallRequest, CallVerdict, request_ghost_call};
use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_session::GhostSeats;
use crate::ghost_switch::{
    BUSY_UPDATE, GhostSpec, SwitchRequest, SwitchVerdict, on_notice, request_ghost_switch,
    switch_in_flight,
};
use crate::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use crate::seat_closing::request_close;
use crate::seat_closing::stop_tests::finish;
use crate::session_end::test_support::reservation;
use crate::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_interface::swap_board::board::{OCCUPANCY, Turn};
use areka_interface::switch_in_flight::{SwitchStage, WelcomeAttempt};

/// 起動の台本が `on_boot`、`answers` は先に答える GET、残りは 204 で答える偽の SHIORI。
pub(super) fn ghost(
    on_boot: &'static str,
    answers: &'static [(&'static str, &'static str)],
) -> FakeShiori {
    const SILENT: [&str; 13] = [
        "OnSecondChange",
        "OnShellChanging",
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
        "OnFirstBoot",
    ];
    FakeShiori::Scripted(Box::new(move || {
        let script = answers
            .iter()
            .fold(standard_script(on_boot), |s, (id, talk)| {
                s.get(*id, Ok(Some((*talk).to_owned())))
            });
        SILENT
            .iter()
            .fold(script, |s, id| s.get(*id, Ok(None)).get(*id, Ok(None)))
            .notify("OnDestroy", Ok(()))
    }))
}

pub(super) fn rig(scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let mut rig = SwitchRig::new(scripts);
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    for folder in ["A", "B"] {
        rig.plant_boot_record(folder);
    }
    rig
}

/// 全部の席の台詞を進め、止まりと入力の段（進行役の在る段は含まない）を回して `done` まで待つ。
#[track_caller]
pub(super) fn run(rig: &mut SwitchRig, mut done: impl FnMut(&SwitchRig) -> bool) -> bool {
    let probe = rig.progress_probe();
    let mut at = dola::now();
    let waited = wait_until(
        &Location::caller().to_string(),
        Progress::Count(&probe),
        || {
            at = at + TimeSpan::from_millis(100);
            for seat in seats(&rig.world) {
                if let Some(dispatcher) = seat_ghost(&rig.world, seat).and_then(|s| s.dispatcher())
                {
                    let _ = dispatcher.send(DispatcherMsg::Tick { now: at });
                }
            }
            crate::ghost_quit::run_ghost_quit_phase(&mut rig.world);
            rig.world.run_schedule(Input);
            done(rig)
        },
    );
    if let Err(failure) = &waited {
        eprintln!("{failure}");
    }
    waited.is_ok()
}

/// `seats` の全員が定常に着き、起動の台詞を終えるまで回す。
pub(super) fn settled(rig: &mut SwitchRig, seats: &[GhostSeatId]) -> bool {
    let steady = seats.iter().all(|&seat| {
        rig.wait_for(|| {
            let sessions = rig.world.non_send::<GhostSeats>();
            let session = sessions.get(seat).expect("席のゴースト");
            let mut notices = session.notices().try_iter();
            notices.any(|notice| matches!(notice, KanadeNotice::Steady))
        })
    });
    steady
        && run(rig, |rig| {
            let booted = |seat| {
                let board = board(&rig.world);
                board.key_at(seat).is_none_or(|key| !board.is_booting(key))
            };
            seats.iter().all(|&seat| idle(rig, seat) && booted(seat))
        })
}

fn idle(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    !status(rig, seat).render().contains("talking")
}

/// 時刻のイベントを 1 回送り、返事の台本が待ち行列に並ぶのを待つ。
fn hold_own_talk(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    let kanade = seat_kanade(&rig.world, seat).expect("kanade");
    kanade
        .send(KanadeMsg::Tick { now: dola::now() })
        .expect("kanade が動いている");
    rig.wait_for(|| {
        let board = board(&rig.world);
        board
            .key_at(seat)
            .is_some_and(|key| board.held_by(key).is_some())
    })
}

/// `request` の間だけ席の開始を待ち行列から外し、受け付けた後に着いて持たれた形にする。
/// `request` の答えと、持たれた時に門が刻みを起こした数を返す。
fn held_after<R>(
    rig: &mut SwitchRig,
    seat: GhostSeatId,
    kind: StartKind,
    request: impl FnOnce(&mut SwitchRig) -> R,
) -> (R, usize) {
    let held = {
        let mut board = board(&rig.world);
        let key = board.key_at(seat).expect("結んだ鍵");
        board.drop_held(key).expect("待っている開始")
    };
    let answer = request(rig);
    let (admitted, wakes) = admit_at(&rig.world, seat, &start(held.talk_id.0, "B", kind));
    assert_eq!(admitted, Admission::Hold);
    (answer, wakes)
}

/// 門が刻みを起こした数だけ進行役を回し、その間の記録を返す。
fn direct(rig: &mut SwitchRig, wakes: usize) -> Vec<CapturedEvent> {
    (0..wakes).flat_map(|_| tick(&mut rig.world)).collect()
}

/// A・B を起こして B を表示中にし、B が時刻の返事の台本を待たせた所まで進める。
pub(super) fn displayed_with_own_talk_held(
    answers: &'static [(&'static str, &'static str)],
) -> (SwitchRig, GhostSeatId) {
    let mut rig = rig(vec![
        ("A", ghost("", &[])),
        ("B", ghost("", answers)),
        ("C", ghost("", &[])),
    ]);
    rig.add_ghost_copy("C");
    rig.boot("A");
    let b = boot_extra(&mut rig, "B");
    assert!(settled(&mut rig, &[GhostSeatId::FIRST, b]));
    assert!(toggle(&mut rig.world, b));
    {
        // ほかのゴーストの台本が先に待っているので、表示中のゴーストの時刻の返事も並ぶ。
        let mut board = board(&rig.world);
        let other = board.enroll();
        let _ = board.admit(other, &StartTalk::new(TalkId(1), "x"), dola::now());
    }
    assert!(hold_own_talk(&rig, b));
    (rig, b)
}

pub(super) const OWN: (&str, &str) = ("OnSecondChange", r"\0own\e");

fn drops(events: &[CapturedEvent]) -> Vec<[Option<String>; 3]> {
    named(
        events,
        "ghost_swap_dropped",
        ["seat", "reason", "operation"],
    )
}

/// 表示中のゴーストが自分の開始を待たせた状態から `request` の操作が `done` まで進むことを、
/// 受け付けの時に持たれていた時と、受け付けの直後に持たれた時の両方で確かめる。
#[track_caller]
fn operation_proceeds(
    operation: &str,
    request: fn(&mut World, GhostSeatId) -> bool,
    done: fn(&SwitchRig, GhostSeatId) -> bool,
) {
    for late in [false, true] {
        let (mut rig, b) = displayed_with_own_talk_held(&[OWN]);

        let ((accepted, wakes), at_request) = capture(|| {
            if late {
                held_after(&mut rig, b, StartKind::WhenIdle, |rig| {
                    request(&mut rig.world, b)
                })
            } else {
                (request(&mut rig.world, b), 0)
            }
        });
        let after = direct(&mut rig, wakes);
        let finished = run(&mut rig, |rig| done(rig, b));
        finish(&mut rig);

        assert!(accepted, "late={late}");
        let dropped = vec![some([&b.to_string(), "operation_started", operation])];
        let expected = if late {
            (vec![], dropped)
        } else {
            (dropped, vec![])
        };
        assert_eq!((drops(&at_request), drops(&after)), expected, "late={late}");
        assert!(finished, "late={late}: 操作が進まない");
    }
}

fn request_switch(world: &mut World, seat: GhostSeatId, ghost: &str) -> SwitchVerdict {
    let request = SwitchRequest {
        ghost: GhostSpec::Folder(ghost.to_owned()),
        raise_event: false,
        origin: ChangeOrigin::Automatic,
        boot_event: None,
    };
    request_ghost_switch(world, seat, request)
}

/// B の実行系が起こし直され、切り替えも読み直しも終わった。
fn rebooted(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    rig.calls("B").len() == 2
        && switch_in_flight(&rig.world, seat).is_none()
        && in_seat_map::<ReloadInFlight>(&rig.world, seat).is_none()
}

/// 着替えは、待たせていた台本を捨てて台詞の切れ目に達する。
#[test]
fn held_start_is_dropped_so_the_skin_switch_proceeds() {
    operation_proceeds(
        "skin_switch",
        |world, seat| {
            let request = SkinRequest {
                kind: SkinKind::Shell,
                target: SkinSpec::Folder("master".to_owned()),
                origin: SkinOrigin::Menu,
            };
            spawn_seat_windows_for_test(world, seat, &[0, 1], "B");
            request_skin_switch(world, seat, request) == SkinVerdict::Accepted
        },
        |rig, seat| {
            let reached =
                match in_seat_map::<SkinSwitchInFlight>(&rig.world, seat).map(|f| &f.stage) {
                    Some(SkinSwitchStage::Waiting {
                        gap,
                        gap_result,
                        build,
                        built,
                    }) => {
                        let reached = gap_result.is_some()
                            || gap
                                .as_ref()
                                .is_some_and(|gap| matches!(gap.try_recv(), Ok(Some(_))));
                        if reached && built.is_none() {
                            // 背景の資産づくりが検体を読み終えてから片付ける。
                            let _ = build.recv_timeout(Duration::from_secs(30));
                        }
                        reached
                    }
                    _ => true,
                };
            reached && idle(rig, seat)
        },
    );
}

/// 読み直しは、待たせていた台本を捨てて起こし直しまで進む。
#[test]
fn held_start_is_dropped_so_the_reload_proceeds() {
    operation_proceeds(
        "reload",
        |world, seat| {
            let request = ReloadRequest {
                target: ReloadTarget::Shiori,
                origin: ReloadOrigin::Script,
                notes: DescriptNotes::default(),
            };
            request_reload(world, seat, request) == ReloadVerdict::Accepted
        },
        rebooted,
    );
}

/// 同じゴーストへの切り替えは、待たせていた台本を捨てて起こし直しまで進む。
#[test]
fn held_start_is_dropped_so_the_switch_to_the_same_ghost_proceeds() {
    operation_proceeds(
        "ghost_switch",
        |world, seat| request_switch(world, seat, "B") == SwitchVerdict::Accepted,
        rebooted,
    );
}

/// 「呼ぶ」は、待たせていた台本を捨てて相手を起こす。
#[test]
fn held_start_is_dropped_so_the_call_proceeds() {
    operation_proceeds(
        "ghost_call",
        |world, seat| {
            let request = CallRequest {
                ghost: GhostSpec::Folder("C".to_owned()),
                raise_event: true,
                origin: ChangeOrigin::Automatic,
            };
            request_ghost_call(world, seat, request) == CallVerdict::Accepted
        },
        |rig, _| seats(&rig.world).len() == 3,
    );
}

/// 1 体の終了は、待たせていた台本を捨てて別れの台詞へ進み、席が降りる。
#[test]
fn held_start_is_dropped_so_the_close_proceeds() {
    let (mut rig, b) = displayed_with_own_talk_held(&[OWN, ("OnClose", r"\0bye\e")]);

    let ((), events) = capture(|| request_close(&mut rig.world, b, 0));
    let left = run(&mut rig, |rig| !seats(&rig.world).contains(&b));
    let calls = rig.calls("B").concat();
    finish(&mut rig);

    assert_eq!(
        drops(&events),
        [[Some(b.to_string()), Some("closing".to_owned()), None]]
    );
    assert!(left, "席が降りない");
    let asked = |c: &RecordedCall| matches!(c, RecordedCall::Get { id, .. } if id == "OnClose");
    assert_eq!(calls.iter().filter(|c| asked(c)).count(), 1);
}

/// 時計を差し替え、切り替えに使う時刻を手で進める。
fn set_clock(rig: &mut SwitchRig) -> Now {
    let now = clock();
    let read = Arc::clone(&now);
    rig.world.resource_mut::<GhostSwap>().clock =
        TalkClock::new(Arc::new(move || *read.lock().expect("時計")));
    now
}

/// 更新の最中に隠れた席の読み直しは、表示中のゴーストの再生中に、受け付けた後の台本が持たれても進み、
/// 起こし直したゴーストの起動の台本は、更新が終わった後に番が来る。
#[test]
fn reload_of_a_hidden_ghost_proceeds_during_an_update_and_then_the_turn_comes() {
    let b_script = ghost("", &[OWN, ("OnGhostChanged", r"\0back\e")]);
    let mut rig = rig(vec![("A", ghost("", &[])), ("B", b_script)]);
    let now = set_clock(&mut rig);
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let b = boot_extra(&mut rig, "B");
    let ready = settled(&mut rig, &[a, b]);
    rig.world
        .get_resource_or_init::<BusyMarks>()
        .set(BUSY_UPDATE, true);
    assert!(toggle(&mut rig.world, a));
    let held = hold_own_talk(&rig, b);
    let (playing, _) = admit_at(&rig.world, a, &start(99, "A", StartKind::Replacing));

    let ((verdict, wakes), at_request) = capture(|| {
        held_after(&mut rig, b, StartKind::Replacing, |rig| {
            request_switch(&mut rig.world, b, "B")
        })
    });
    let events = direct(&mut rig, wakes);
    let reloaded = run(&mut rig, |rig| rebooted(rig, b));
    let queued = rig.wait_for(|| {
        let board = board(&rig.world);
        board
            .key_at(b)
            .is_some_and(|key| board.held_by(key).is_some())
    });
    let ended = {
        let mut board = board(&rig.world);
        let key = board.key_at(a).expect("結んだ鍵");
        board.ended(key, TalkId(99), at_ms(0))
    };
    set(&now, at_ms(0) + OCCUPANCY);
    tick(&mut rig.world);
    let during = board(&rig.world).displayed_seat();
    rig.world
        .get_resource_or_init::<BusyMarks>()
        .set(BUSY_UPDATE, false);
    tick(&mut rig.world);
    let after = board(&rig.world).displayed_seat();
    let played = play_out(&rig, b);
    finish(&mut rig);

    assert_eq!(
        (ready, held, playing, verdict, ended),
        (true, true, Admission::Pass, SwitchVerdict::Accepted, true)
    );
    assert!(drops(&at_request).is_empty());
    assert!(reloaded, "読み直しが進まない");
    assert_eq!(
        drops(&events),
        [some([&b.to_string(), "operation_started", "ghost_switch"])]
    );
    assert!(queued);
    assert_eq!((during, after, played), (Some(a), Some(b), true));
}

/// 切り替え・読み直しの迎え入れの間、結ぶ前に持たれた起動の台本は捨てられず、終わった後に再生される。
#[test]
fn boot_script_held_before_binding_plays_after_the_welcome() {
    for reloading in [false, true] {
        let mut rig = rig(vec![("A", ghost(r"\0hello\e", &[]))]);
        board(&rig.world).enter_remembered();
        let balloon = BalloonDecision {
            route: BalloonRoute::Companion,
            dir: rig.cfg("A").balloon_root,
            folder: Some(BALLOON.to_owned()),
        };
        let session = rig.boot_unseated("A", balloon);
        let key = rig.world.resource::<GhostSwap>().pending.expect("鍵");
        let held = rig.wait_for(|| board(&rig.world).held_by(key).is_some());
        // 定常の知らせは後で手で届ける（進行役と同じ段の終わりの相が先に汲まないようにする）。
        let steady = rig.wait_for(|| {
            let mut notices = session.seated.notices().try_iter();
            notices.any(|notice| matches!(notice, KanadeNotice::Steady))
        });
        seat_for_test(&mut rig.world, session);
        let a = GhostSeatId::FIRST;
        let welcome = SwitchStage::Welcoming {
            attempt: WelcomeAttempt::Target,
        };
        put_in_seat_map(&mut rig.world, a, reservation(welcome));
        if reloading {
            let flight = ReloadInFlight {
                target: ReloadTarget::Shiori,
                origin: ReloadOrigin::Script,
                ghost: "A".to_owned(),
                stage: ReloadStage::Switching {
                    reserved: "ghost/B".into(),
                },
            };
            put_in_seat_map(&mut rig.world, a, flight);
        }

        let during = tick(&mut rig.world);
        let waiting = board(&rig.world).held_by(key).is_some();
        on_notice(&mut rig.world, a, KanadeNotice::Steady);
        let after = tick(&mut rig.world);
        let started = board(&rig.world).turn_due(dola::now()) == Turn::Playing;
        let played = play_out(&rig, a);
        finish(&mut rig);

        assert_eq!(
            (held, steady, waiting),
            (true, true, true),
            "読み直し={reloading}"
        );
        assert!(drops(&during).is_empty() && drops(&after).is_empty());
        assert_eq!(named(&after, "ghost_swap_released", ["seat"]).len(), 1);
        assert_eq!((started, played), (true, true), "読み直し={reloading}");
    }
}
