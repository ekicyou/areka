//! 席ごとの kanade の知らせの受け口。
//!
//! 1. 起こしたゴーストの知らせは、そのゴーストの席の受信端へ届く（起動ごとに channel を作る）。
//! 2. 席を降ろすとき、受信端に残った知らせは `seat`・`ghost`・件数・種類つきの 1 行で記録して捨てる。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{CancelReason, KanadeNotice};
use areka_runtime::spine::{Progress, wait_recv};
use bevy_ecs::world::World;
use log_capture_kit::{LineFormat, capture_lines};

use crate::boot_config::{ConfigInputs, CurrentGhost};
use crate::boot_resolve::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use crate::ghost_seats_test_support::session_for_test;
use crate::ghost_session::{GhostSeatOrigin, GhostSession, seat_session, unseat};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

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
    let got = wait_recv("A の定常到達", Progress::Count(&probe), session.notices());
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
    session.replace_notices_for_test(rx);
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
        down.notices().try_recv().is_err(),
        "残った知らせは汲んで捨てた"
    );
}
