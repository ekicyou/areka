//! 前回の並びの残りを本体の起動で順に起こすことの決定論テスト（偽の SHIORI）。

use std::sync::mpsc;

use areka_kanade::CloseReason;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching};
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_session::GhostSeatOrigin;
use areka_session::ghost_session::GhostSeats;
use areka_session::ghost_session::ghost_seats::seat_origin;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::boot_restored;

fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

fn rig_with(folders: &[&'static str]) -> SwitchRig {
    let scripts = folders
        .iter()
        .map(|&f| {
            let text = format!(r"\0{f}\e");
            (
                f,
                FakeShiori::Scripted(Box::new(move || standard_script(&text))),
            )
        })
        .collect();
    let mut rig = crate::sample_test_support::switch_rig(scripts);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig
}

fn seats(rig: &SwitchRig) -> Vec<GhostSeatId> {
    rig.world
        .resource::<GhostSeatIndex>()
        .in_boot_order()
        .collect()
}

fn shut_down(rig: &mut SwitchRig, seat: GhostSeatId) -> bool {
    let Some(session) = rig.world.non_send_mut::<GhostSeats>().take(seat) else {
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

fn shut_all(rig: &mut SwitchRig) {
    for seat in seats(rig).into_iter().rev() {
        assert!(shut_down(rig, seat), "席を降ろす");
    }
}

/// 並び A・B の先頭 A が起動の席で起き、残りの B がふつうの席でその後に起きる。
#[test]
fn restored_rest_boots_in_order_after_the_startup_seat() {
    let mut rig = rig_with(&["A", "B"]);
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = first_seat(&rig.world).expect("A の席");
    let rest = vec![rig.root.ghost_dir("B")];
    boot_restored(&mut rig.world, &rest);
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    let on_boot = rig.calls("B").last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Get { id, .. } if id == "OnBoot"))
    });
    let order = seats(&rig);
    let by_folder: Vec<_> = ["A", "B"]
        .iter()
        .map(|f| {
            rig.world
                .non_send::<GhostSeats>()
                .seat_of_folder(&rig.root.ghost_dir(f))
        })
        .collect();
    let origins: Vec<_> = order.iter().map(|&s| seat_origin(&rig.world, s)).collect();
    shut_all(&mut rig);
    assert_eq!(order.first(), Some(&a), "先頭が起動の席");
    assert_eq!(
        by_folder,
        order.into_iter().map(Some).collect::<Vec<_>>(),
        "並びの順"
    );
    assert_eq!(origins, vec![Some(GhostSeatOrigin::Startup); 2]);
    assert!(on_boot, "B にふつうの起動のイベント");
}

/// 見つからない 1 体と起動の席と同じフォルダは `restore_skipped` で飛ばし、残りを起こす。
#[test]
fn missing_and_startup_duplicate_are_skipped_and_the_rest_boots() {
    let mut rig = rig_with(&["A", "B"]);
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let rest = vec![
        rig.root.ghost_dir("Missing"),
        rig.root.ghost_dir("A"),
        rig.root.ghost_dir("B"),
    ];
    let ((), events) = capture(|| boot_restored(&mut rig.world, &rest));
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    let count = seats(&rig).len();
    shut_all(&mut rig);
    let skipped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("restore_skipped"))
        .map(|e| {
            (
                e.field("ghost").unwrap_or_default().to_owned(),
                e.field_str("reason").unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        skipped,
        vec![
            ("Missing".to_owned(), "not_found".to_owned()),
            ("A".to_owned(), "duplicate".to_owned()),
        ]
    );
    assert_eq!(count, 2, "A と B の 2 席");
}
