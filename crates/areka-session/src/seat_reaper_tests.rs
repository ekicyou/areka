//! 降ろしの手の決定論テスト（join の止まる偽の後始末・偽の SHIORI の実行系）。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_kanade::CloseReason;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_runtime::spine::RecordedCall;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_shutdown::take_seats_for_exit;
use crate::ghost_session::ghost_seats::seat_names;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

fn seats(n: usize) -> Vec<GhostSeatId> {
    let mut world = World::new();
    (0..n)
        .map(|i| {
            GhostSeatIndex::allocate(
                &mut world,
                GhostSeatNames {
                    name: format!("g{i}"),
                    sakura_name: String::new(),
                },
            )
            .0
        })
        .collect()
}

/// 待ち切れる長さの期限（降ろし終えたらすぐ戻るので、この長さを待つのは赤のときだけ）。
fn roomy() -> WaitBudget {
    WaitBudget {
        started: Instant::now(),
        limit: Duration::from_secs(60),
    }
}

fn expired() -> WaitBudget {
    WaitBudget {
        started: Instant::now(),
        limit: Duration::ZERO,
    }
}

fn failed() -> windows::core::Result<()> {
    Err(windows::core::Error::from_hresult(
        windows::Win32::Foundation::E_FAIL,
    ))
}

fn summary(seats: &[ReapedSeat]) -> Vec<(GhostSeatId, &str, bool)> {
    seats
        .iter()
        .map(|s| (s.seat, s.ghost.as_str(), s.ok))
        .collect()
}

#[test]
fn reaping_returns_while_the_teardown_is_still_blocked() {
    let seat = seats(1)[0];
    let (release, blocked) = mpsc::channel::<()>();
    let mut reaper = SeatReaper::default();

    reaper.reap_with(seat, "g0".to_owned(), move || {
        let _ = blocked.recv();
        Ok(())
    });

    assert!(
        reaper.take_finished().is_empty(),
        "後始末はまだ止まっている"
    );
    assert_eq!(reaper.reaping(), vec![seat]);

    release.send(()).expect("後始末を進める");
    let waited = reaper.wait(roomy());

    assert_eq!(summary(&waited.finished), vec![(seat, "g0", true)]);
    assert!(waited.cut.is_empty());
    assert!(reaper.reaping().is_empty());
}

#[test]
fn a_seat_still_going_down_at_the_deadline_is_cut_and_logged() {
    let seat = seats(1)[0];
    let (release, blocked) = mpsc::channel::<()>();
    let mut reaper = SeatReaper::default();
    reaper.reap_with(seat, "g0".to_owned(), move || {
        let _ = blocked.recv();
        Ok(())
    });

    let (waited, events) = capture(|| reaper.wait(expired()));

    assert!(waited.finished.is_empty());
    assert_eq!(
        waited
            .cut
            .iter()
            .map(|c| (c.seat, c.ghost.as_str()))
            .collect::<Vec<_>>(),
        vec![(seat, "g0")]
    );
    let cuts: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_down_cut"))
        .map(|e| {
            (
                e.level,
                e.field("seat").unwrap_or_default().to_owned(),
                e.field_str("ghost").unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        cuts,
        vec![(tracing::Level::WARN, seat.to_string(), "g0".to_owned())]
    );
    assert!(reaper.reaping().is_empty(), "打ち切った席は待ちから外れる");

    release.send(()).expect("後始末を進める");
    assert!(
        reaper.wait(roomy()).finished.is_empty(),
        "打ち切った席の後からの終わりは数えない"
    );
}

#[test]
fn a_teardown_that_fails_or_panics_is_reported_as_not_ok() {
    let ids = seats(3);
    let mut reaper = SeatReaper::default();
    reaper.reap_with(ids[0], "g0".to_owned(), failed);
    reaper.reap_with(ids[1], "g1".to_owned(), || panic!("後始末が倒れた"));
    reaper.reap_with(ids[2], "g2".to_owned(), || Ok(()));

    let mut waited = reaper.wait(roomy());
    waited.finished.sort_by_key(|s| s.seat);

    assert_eq!(
        summary(&waited.finished),
        vec![
            (ids[0], "g0", false),
            (ids[1], "g1", false),
            (ids[2], "g2", true)
        ]
    );
    assert!(waited.cut.is_empty());
}

fn notified(rig: &SwitchRig, folder: &str, wanted: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == wanted))
    })
}

#[test]
fn real_sessions_go_down_on_the_background_thread() {
    let script = |text: &'static str| FakeShiori::Scripted(Box::new(move || standard_script(text)));
    let mut rig = SwitchRig::new(vec![("A", script(r"\0A\e")), ("B", script(r"\0B\e"))]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig.boot("A");
    assert!(
        rig.pump_until(|rig| notified(rig, "A", "basewareversion")),
        "A が起きない"
    );
    let b_dir = rig.root.ghost_dir("B");
    boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(
        rig.pump_until(|rig| notified(rig, "B", "basewareversion")),
        "B が起きない"
    );

    let mut reaper = SeatReaper::default();
    for down in take_seats_for_exit(&mut rig.world) {
        let ghost = seat_names(&down.session).name;
        reaper.reap(
            down.seat,
            ghost,
            down.session.detach_for_reap(),
            CloseReason::User { scope: 0 },
        );
    }
    let waited = reaper.wait(roomy());

    assert_eq!(
        (
            waited.finished.iter().filter(|s| s.ok).count(),
            waited.cut.len(),
            notified(&rig, "A", "OnClose"),
            notified(&rig, "B", "OnClose"),
        ),
        (2, 0, true, true)
    );
}
