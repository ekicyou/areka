use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_kanade::{KanadeNotice, KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind};
use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::*;
use log_capture_kit::capture;

use super::{silent_close, treats_as_close};
use crate::app_exit::{ExitOrigin, FirstExit, fault_of};
use crate::ghost_session::GhostSeats;
use crate::ghost_switch_test_support::{FakeShiori, Stall};
use crate::seat_closing::request_close_all;
use crate::seat_closing::stop_tests::{
    boot_pair, booted, finish, ghost, memory, pump, rig, route, script, seats,
};
use crate::session_mark::{MarkVerdict, session_mark_verdict};

/// 手空きの確かめ（500 ms ごと）より十分に長い、旗を待つ上限。
const FLAG_WAIT: Duration = Duration::from_secs(10);

fn fault() -> KanadeStopCause {
    KanadeStopCause::Fault(ShioriFault {
        kind: ShioriFaultKind::Disconnected,
        reason: "pipe closed".to_owned(),
    })
}

#[test]
fn fault_while_closing_unobserved_at_accept_and_exited_now_is_a_close() {
    assert!(treats_as_close(&fault(), true, false, true));
}

#[test]
fn any_missing_condition_keeps_the_fault() {
    assert!(!treats_as_close(&fault(), false, false, true));
    assert!(!treats_as_close(&fault(), true, true, true));
    assert!(!treats_as_close(&fault(), true, false, false));
    for cause in [
        KanadeStopCause::CloseSilent,
        KanadeStopCause::Quit,
        KanadeStopCause::Forced,
    ] {
        for closing in [false, true] {
            for gone_at_accept in [false, true] {
                for exited_now in [false, true] {
                    assert!(
                        !treats_as_close(&cause, closing, gone_at_accept, exited_now),
                        "{cause:?} {closing} {gone_at_accept} {exited_now}"
                    );
                }
            }
        }
    }
}

#[test]
fn silent_close_drops_the_script() {
    let stopped = KanadeStopped {
        cause: fault(),
        handoff: None,
        closing_script: Some("\\-".to_owned()),
    };
    assert_eq!(
        silent_close(stopped),
        KanadeStopped {
            cause: KanadeStopCause::CloseSilent,
            handoff: None,
            closing_script: None,
        }
    );
}

#[test]
fn seat_without_closing_entry_or_runtime_is_left_as_is() {
    let world = World::new();
    let seat = GhostSeatId::FIRST;
    let stopped = KanadeStopped {
        cause: fault(),
        handoff: None,
        closing_script: None,
    };
    assert!(!super::helper_exited(&world, seat));
    assert_eq!(super::reclassify(&world, seat, stopped.clone()), stopped);
}

#[test]
fn accept_records_the_death_observed_before_sending_not_a_fresh_read() {
    let mut world = World::new();
    let seat = GhostSeatId::FIRST;
    crate::seat_closing::accept(
        &mut world,
        seat,
        areka_kanade::CloseReason::User { scope: 0 },
        0,
        true,
    );
    let closing = world.resource::<crate::seat_closing::SeatClosing>();
    assert!(
        closing
            .closing
            .iter()
            .any(|e| e.seat == seat && e.helper_gone_at_accept)
    );
}

#[test]
fn close_all_ends_silently_when_one_seat_closes_and_the_other_faults_after_its_helper_died() {
    let stall = Stall::at("OnCloseAll");
    let mut rig = rig(vec![
        ("A", ghost("A")),
        (
            "B",
            FakeShiori::ScriptedStalled(script(r"\0B\e"), stall.clone()),
        ),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");
    let (b_notices, b_rx) = mpsc::channel();
    rig.world
        .non_send_mut::<GhostSeats>()
        .get_mut(b)
        .expect("B の席")
        .replace_notices_for_test(b_rx);
    let probe = rig
        .world
        .non_send::<GhostSeats>()
        .get(b)
        .and_then(|s| s.runtime())
        .expect("B の実行系")
        .shiori_probe()
        .clone();

    let ((), events) = capture(|| {
        request_close_all(&mut rig.world, a, 0);
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&a) && stall.entered()),
            "A が降りないか B が終わりの握手に入らない"
        );
        assert!(
            !probe.helper_exited(),
            "受け付けの時点では死を観測していない"
        );
        stall.end_helper();
        stall.release();
        let deadline = Instant::now() + FLAG_WAIT;
        while !probe.helper_exited() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            probe.helper_exited(),
            "B の手伝いの死が {FLAG_WAIT:?} で観測されない"
        );
        b_notices
            .send(KanadeNotice::Stopped(KanadeStopped {
                cause: fault(),
                handoff: None,
                closing_script: None,
            }))
            .expect("B の受け口");
        route(&mut rig.world);
    });

    let first = rig.world.get_resource::<FirstExit>().map(|f| f.0.clone());
    let reclassified = events
        .iter()
        .filter(|e| {
            e.field_str("event") == Some("close_helper_exited")
                && e.field_str("phase") == Some("close_request_unread")
        })
        .count();
    let observed = (
        rig.exit_requested(),
        first.clone(),
        first.as_ref().and_then(fault_of).cloned(),
        session_mark_verdict(first.as_ref(), false, false, true),
        memory(&rig).1,
        reclassified,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            true,
            Some(ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent)),
            None,
            MarkVerdict::Clear,
            Some("A|B".to_owned()),
            1,
        ),
        "終了の指示・終わりの出所・告知なし・印を消す・名簿・写し直しの記録: {events:?}"
    );
}
