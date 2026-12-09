//! 2 体目以降の席の由来と、起動中の印・最後に使ったゴーストの並びの決定論テスト（偽の SHIORI）。

use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::tests::{booted, rig_with_a, shut_down};
use super::*;
use crate::boot_resolve::{read_last_ghost, read_session_mark};
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::seat_roster::SeatRoster;

fn scripted(folder: &str) -> FakeShiori {
    let text = format!(r"\0{folder}\e");
    FakeShiori::Scripted(Box::new(move || standard_script(&text)))
}

fn rig_for(first: &str, second: &str) -> SwitchRig {
    let mut rig = SwitchRig::new(vec![(first, scripted(first)), (second, scripted(second))]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig
}

/// 名簿の書き込みの記録の (印, 記憶)。
type Written = (String, String);

/// `first` を起動の席で、`second` を `origin` の 2 体目で起こし、両方を降ろす。
/// 返すのは起動中の印・最後に使ったゴーストと、2 体目を起こす間の名簿の書き込みの (印, 記憶)・控えた数。
fn boot_pair(
    mut rig: SwitchRig,
    first: &str,
    second: &str,
    origin: GhostSeatOrigin,
) -> (Option<String>, Option<String>, Vec<Written>, usize) {
    rig.boot(first);
    assert!(rig.pump_until(|rig| booted(rig, first)), "1 体目が起きない");
    let a = first_seat(&rig.world).expect("1 体目の席");
    let dir = rig.root.ghost_dir(second);
    let (got, events) = capture(|| boot_extra_seat(&mut rig.world, &dir, origin));
    let b = got.expect("2 体目を起こす");
    assert!(
        rig.pump_until(|rig| booted(rig, second)),
        "2 体目が起きない"
    );
    let writes = events
        .iter()
        .filter(|e| e.field_str("event") == Some("roster_written"))
        .map(|e| {
            (
                e.field("running").unwrap_or_default().to_owned(),
                e.field("last").unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let observed = (
        read_session_mark(&rig.app_dir()),
        read_last_ghost(&rig.app_dir()),
        writes,
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("roster_withheld"))
            .count(),
    );
    assert_eq!(
        (shut_down(&mut rig, b), shut_down(&mut rig, a)),
        (true, true)
    );
    observed
}

fn pair(s: &str) -> (String, String) {
    (s.to_owned(), s.to_owned())
}

#[test]
fn startup_seats_keep_both_in_boot_order_whichever_boots_first() {
    for (first, second) in [("A", "B"), ("B", "A")] {
        let both = format!("{first}|{second}");
        assert_eq!(
            boot_pair(
                rig_for(first, second),
                first,
                second,
                GhostSeatOrigin::Startup
            ),
            (
                Some(both.clone()),
                Some(both.clone()),
                vec![(both.clone(), first.to_owned()), pair(&both)],
                0,
            ),
            "印・記憶・起こす前に印へ加えてから定常で記憶へ"
        );
    }
}

#[test]
fn called_seat_joins_mark_and_last_like_a_startup_seat() {
    let both = "A|B".to_owned();
    assert_eq!(
        boot_pair(rig_for("A", "B"), "A", "B", GhostSeatOrigin::Called),
        (
            Some(both.clone()),
            Some(both.clone()),
            vec![(both.clone(), "A".to_owned()), pair(&both)],
            0,
        ),
        "印・記憶・起こす前に印へ加えてから定常で記憶へ"
    );
}

#[test]
fn test_entry_seat_stays_out_of_mark_and_last() {
    assert_eq!(
        boot_pair(rig_for("A", "B"), "A", "B", GhostSeatOrigin::TestEntry),
        (Some("A".to_owned()), Some("A".to_owned()), Vec::new(), 0)
    );
}

#[test]
fn argv_session_writes_neither_key_for_a_startup_or_called_seat() {
    for origin in [GhostSeatOrigin::Startup, GhostSeatOrigin::Called] {
        let mut rig = rig_for("A", "B");
        rig.world.insert_resource(SeatRoster::new(false));
        assert_eq!(
            boot_pair(rig, "A", "B", origin),
            (None, None, Vec::new(), 0),
            "{origin:?}"
        );
    }
}

#[test]
fn readonly_run_writes_neither_key_for_a_startup_or_called_seat() {
    for origin in [GhostSeatOrigin::Startup, GhostSeatOrigin::Called] {
        let rig = rig_for("A", "B");
        let app = rig.app_dir();
        let _guard = WithholdGuard::under(&app);
        let (_, _, writes, withheld) = boot_pair(rig, "A", "B", origin);
        assert_eq!(
            (writes, withheld, app.exists()),
            (Vec::new(), 2, false),
            "書いた記録・控えた記録（起こす前と定常）・置き場: {origin:?}"
        );
    }
}

#[test]
fn refused_startup_or_called_boot_takes_the_ghost_back_out_of_the_mark() {
    for origin in [GhostSeatOrigin::Startup, GhostSeatOrigin::Called] {
        let (mut rig, a) = rig_with_a(FakeShiori::WiringFail);
        let b_dir = rig.root.ghost_dir("B");

        let (got, events) = capture(|| boot_extra_seat(&mut rig.world, &b_dir, origin));
        let marks: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("roster_written"))
            .filter_map(|e| e.field("running").map(str::to_owned))
            .collect();
        let observed = (
            matches!(got, Err(ExtraSeatRefusal::BootFailed { .. })),
            marks,
            read_session_mark(&rig.app_dir()),
            read_last_ghost(&rig.app_dir()),
        );
        assert!(shut_down(&mut rig, a));

        assert_eq!(
            observed,
            (
                true,
                vec!["A|B".to_owned(), "A".to_owned()],
                Some("A".to_owned()),
                Some("A".to_owned()),
            ),
            "断り・起こす前に加えて断りで外す・印・記憶: {origin:?}"
        );
    }
}
