//! 席ごとの kanade の知らせの受け口。
//!
//! 1. 起こしたゴーストの知らせは、そのゴーストの席の受信端へ届く（起動ごとに channel を作る）。
//! 2. 席を降ろすとき、受信端に残った知らせは `seat`・`ghost`・件数・種類つきの 1 行で記録して捨てる。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{CancelReason, KanadeNotice};
use areka_runtime::spine::{Progress, wait_recv};
use bevy_ecs::world::World;
use log_capture_kit::{LineFormat, capture_lines};

use crate::ghost_seats_test_support::session_for_test;
use crate::ghost_session::{GhostSeatOrigin, GhostSession, seat_session, unseat};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};

fn current(dir: &std::path::Path) -> CurrentGhost {
    CurrentGhost {
        cfg: ConfigInputs {
            ghost_root: dir.to_path_buf(),
            balloon_root: dir.join("balloon"),
        },
        ghost: GhostDecision {
            route: GhostRoute::Memory,
            dir: dir.to_path_buf(),
            folder: Some("a".to_owned()),
        },
        balloon: BalloonDecision {
            route: BalloonRoute::Memory,
            dir: dir.join("balloon"),
            folder: Some("balloon".to_owned()),
        },
    }
}

/// # 非空虚性
/// 起動が席の受信端へ送り口を結ばなければ、受信端は切れていて定常到達は届かない。
#[test]
fn a_booted_ghost_sends_its_notices_to_its_own_seat() {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(""))),
    )]);
    rig.boot("A");
    let probe = rig.progress_probe();
    let session = session_for_test(&rig.world).expect("A の席が据わっている");
    let mut got = wait_recv("A の定常到達", Progress::Count(&probe), session.notices());
    if matches!(got, Ok(KanadeNotice::DefaultPositions { .. })) {
        got = wait_recv("A の定常到達", Progress::Count(&probe), session.notices());
    }
    assert!(
        matches!(got, Ok(KanadeNotice::Steady)),
        "A の席の受信端へ定常到達が届く: {got:?}"
    );
    assert!(rig.shutdown());
}

/// # 非空虚性
/// 降ろすときに汲まなければ記録の行は 0 で、知らせは受信端に残る。
#[test]
fn unseating_logs_and_discards_the_notices_left_in_the_seat() {
    let mut world = World::new();
    let dir = PathBuf::from(r"C:\ghosts\a");
    let (tx, rx) = mpsc::channel();
    let mut session = GhostSession::for_test(None, dir.clone());
    session.seated.replace_notices_for_test(rx);
    let seat = seat_session(&mut world, session, current(&dir), GhostSeatOrigin::Startup);
    tx.send(KanadeNotice::Steady).unwrap();
    tx.send(KanadeNotice::ChangeCancelled {
        reason: CancelReason::UserBreak,
    })
    .unwrap();

    let (down, logs) = capture_lines(LineFormat::LevelTargetFields, || unseat(&mut world, seat));

    let lines: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("event=\"seat_notices_discarded\""))
        .collect();
    assert_eq!(lines.len(), 1, "残った知らせの記録は 1 行: {logs:#?}");
    let line = lines[0];
    assert!(line.contains("level=WARN"), "{line}");
    assert!(line.contains(&format!("seat={seat}")), "{line}");
    assert!(line.contains("ghost=a"), "{line}");
    assert!(line.contains("count=2"), "{line}");
    assert!(
        line.contains("Steady") && line.contains("ChangeCancelled"),
        "{line}"
    );
    let down = down.expect("降ろした席のゴーストが返る");
    assert!(
        down.seated.notices().try_recv().is_err(),
        "残った知らせは汲んで捨てた"
    );
}

/// B の実行系を組み直すと B の席の受信端に残った知らせだけを B の席の行で汲み、A の席の受信端の知らせは残る。
#[test]
fn rebuilding_b_drains_only_b_notices() {
    let script = |on_boot: &'static str| {
        FakeShiori::Scripted(Box::new(move || {
            standard_script(on_boot).get("username", Ok(None))
        }))
    };
    let mut rig = SwitchRig::new(vec![("A", script("")), ("B", script(""))]);
    rig.world
        .insert_resource(wintf::ecs::widget::bitmap_source::WintfTaskPool::new());
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let a = crate::ghost_seats_test_support::first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = crate::ghost_seat_extra::boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(
        rig.pump_until(|rig| rig.calls("B").last().is_some_and(|calls| {
            calls.iter().any(|c| {
                matches!(c, areka_runtime::spine::RecordedCall::Notify { id, .. } if id == "basewareversion")
            })
        })),
        "B が起きない"
    );
    for seat in [a, b] {
        let (tx, rx) = mpsc::channel();
        tx.send(KanadeNotice::Steady).unwrap();
        rig.world
            .non_send_mut::<crate::ghost_session::GhostSeats>()
            .get_mut(seat)
            .expect("席のセッション")
            .replace_notices_for_test(rx);
    }

    let (answer, events) = log_capture_kit::capture(|| {
        crate::ghost_session::rebuild_runtime_in_place(&mut rig.world, b, "B")
    });

    let drained: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_notices_discarded"))
        .map(|e| e.field("seat").unwrap_or_default().to_owned())
        .collect();
    let a_left = rig
        .world
        .non_send::<crate::ghost_session::GhostSeats>()
        .get(a)
        .expect("A の席")
        .notices()
        .try_iter()
        .count();
    let down = [b, a].map(|seat| shut_down(&mut rig, seat));
    assert!(
        matches!(answer, crate::ghost_session::RuntimeRebuild::Rebuilt),
        "{answer:?}"
    );
    assert_eq!(
        (drained, a_left, down),
        (vec![b.to_string()], 1, [true, true]),
        "汲んだ行の席・A に残る知らせの数・降りたか（B・A）"
    );
}

fn shut_down(rig: &mut SwitchRig, seat: areka_placement::seat::GhostSeatId) -> bool {
    let Some(session) = take_seat_session_for_test(&mut rig.world, seat) else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    areka_runtime::spine::run_bounded_watching(
        "席のゴーストを降ろす",
        Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(areka_kanade::CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}
