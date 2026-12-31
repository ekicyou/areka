//! 強制退避・煙の確かめの自動終了・記憶を書けない終わりで 2 席とも今の道で降り `OnCloseAll` を送らない結合テスト（偽の SHIORI・実際の窓は作らない）。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching};
use areka_sylphya::{PersistFailure, PersistFailureCause, PersistKey, PersistScope};
use log_capture_kit::capture;

use super::stop_tests::{boot_pair, booted, ghost, pump, rig, seats};
use super::*;
use crate::ghost_seats_shutdown::{SeatToDown, shutdown_all_seats, take_seats_for_exit};
use crate::ghost_switch_test_support::SwitchRig;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_runtime::app_exit::quit_app;

fn memory_failure() -> PersistFailure {
    PersistFailure {
        scope: PersistScope::App,
        dir: Some(PathBuf::from(r"C:\areka\profile\areka")),
        keys: vec![PersistKey::LastGhost],
        cause: PersistFailureCause::Io("disk full".to_owned()),
    }
}

/// 終わりの語（`OnCloseAll` の GET と NOTIFY・`OnClose` の GET と NOTIFY）の届いた並び。
fn close_calls(rig: &SwitchRig, folder: &str) -> Vec<String> {
    rig.calls(folder)
        .last()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| match c {
            RecordedCall::Get { id, .. } if id.starts_with("OnClose") => Some(format!("GET {id}")),
            RecordedCall::Notify { id, .. } if id.starts_with("OnClose") => {
                Some(format!("NOTIFY {id}"))
            }
            _ => None,
        })
        .collect()
}

fn go_down(rig: &SwitchRig, seats: Vec<SeatToDown>) -> bool {
    let mut wirings = Vec::new();
    let sendable: Vec<_> = seats
        .into_iter()
        .map(|s| {
            let (session, wiring) = s.session.into_sendable_for_test();
            wirings.push(wiring);
            (s.seat, session, s.quit)
        })
        .collect();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    run_bounded_watching(
        "全部の席を降ろす",
        Progress::Count(&probe),
        move || {
            let seats = sendable
                .into_iter()
                .map(|(seat, session, quit)| SeatToDown {
                    seat,
                    session: session.into_inner(),
                    quit,
                })
                .collect();
            let down = shutdown_all_seats(seats, CloseReason::User { scope: 0 }, None);
            let _ = tx.send(down.result.is_ok() && down.seats.iter().all(|s| s.ok && !s.cut));
        },
    );
    drop(wirings);
    rx.recv().expect("降ろしの結果")
}

fn end_two_seats_by(origin: ExitOrigin) {
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");

    let (seats_down, events) = capture(|| {
        quit_app(&mut rig.world, origin.clone());
        let seats = take_seats_for_exit(&mut rig.world);
        assert_eq!(
            seats.iter().map(|s| (s.seat, s.quit)).collect::<Vec<_>>(),
            vec![(a, false), (b, false)],
            "終わりを起こした席は無く、起きた順に降ろす"
        );
        go_down(&rig, seats)
    });

    let first = rig.world.get_resource::<FirstExit>().map(|f| f.0.clone());
    assert_eq!(
        (
            rig.exit_requested(),
            first,
            seats_down,
            close_calls(&rig, "A"),
            close_calls(&rig, "B"),
            seats(&rig),
        ),
        (
            true,
            Some(origin),
            true,
            vec!["NOTIFY OnClose".to_owned()],
            vec!["NOTIFY OnClose".to_owned()],
            vec![a, b],
        ),
        "{events:?}"
    );
}

#[test]
fn an_escape_takes_both_seats_down_through_force_quit_without_on_close_all() {
    end_two_seats_by(ExitOrigin::Escape);
}

#[test]
fn a_smoke_auto_exit_takes_both_seats_down_through_force_quit_without_on_close_all() {
    end_two_seats_by(ExitOrigin::Smoke);
}

#[test]
fn a_memory_write_failure_takes_both_seats_down_through_force_quit_without_on_close_all() {
    let failure = memory_failure();
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");

    let (seats_down, events) = capture(|| {
        crate::write_failure::fatal(&mut rig.world, failure.clone());
        let seats = take_seats_for_exit(&mut rig.world);
        go_down(&rig, seats)
    });

    let first = rig.world.get_resource::<FirstExit>().map(|f| f.0.clone());
    assert_eq!(
        (
            rig.exit_requested(),
            first,
            seats_down,
            close_calls(&rig, "A"),
            close_calls(&rig, "B"),
            seats(&rig),
        ),
        (
            true,
            Some(ExitOrigin::MemoryWriteFailed(failure)),
            true,
            vec!["NOTIFY OnClose".to_owned()],
            vec!["NOTIFY OnClose".to_owned()],
            vec![a, b],
        ),
        "{events:?}"
    );
}
