//! OS のセッションの終了で 2 席を降ろすときの席ごとの結果と起動中の印の結合テスト（偽の SHIORI・実際の窓は作らない）。

use areka_interface::seat_ghost::{SeatGhost, seat_ghost};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use areka_kanade::{ShioriProbe, WaitBudget};
use areka_runtime::spine::hold_support::HoldAt;
use areka_runtime::spine::{Progress, RecordedCall, ScriptedShioriHandle, wait_until};
use log_capture_kit::{CapturedEvent, capture};

use super::stop_tests::{boot_pair, booted, finish, ghost, memory, pump, rig, seats};
use super::*;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_shutdown::lead_seat;
use crate::ghost_session::GhostSeatOrigin;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::session_end::end_session_from;
use crate::session_end::test_support::end_session;
use crate::session_end::test_support::event_field;

const WIDE: Duration = Duration::from_secs(60);
const NARROW: Duration = Duration::from_millis(50);

/// `OnClose` の NOTIFY で解かれるまで固まる偽の SHIORI。
fn held(folder: &str) -> FakeShiori {
    let text = format!(r"\0{folder}\e");
    FakeShiori::Scripted(Box::new(move || {
        standard_script(&text)
            .get("OnCloseAll", Ok(None))
            .get("OnClose", Ok(None))
            .hold_at(HoldAt::Notify("OnClose"))
    }))
}

fn pair(a: FakeShiori, b: FakeShiori) -> (SwitchRig, GhostSeatId, GhostSeatId) {
    let mut rig = rig(vec![("A", a), ("B", b)]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");
    (rig, a, b)
}

/// 起こした後の NOTIFY のうち終わりの 2 つ（id と Reference0）。
fn close_notifies(rig: &SwitchRig, folder: &str) -> Vec<(String, String)> {
    rig.calls(folder)
        .last()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| match c {
            RecordedCall::Notify { id, references } if id == "OnCloseAll" || id == "OnClose" => {
                Some((id, references.first().cloned().unwrap_or_default()))
            }
            _ => None,
        })
        .collect()
}

fn named(events: &[CapturedEvent], event: &str, field: &str) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(event))
        .filter_map(|e| e.field_str(field).map(str::to_owned))
        .collect()
}

fn probe(rig: &SwitchRig, seat: GhostSeatId) -> ShioriProbe {
    seat_ghost(&rig.world, seat)
        .and_then(SeatGhost::runtime)
        .expect("席に実行系が在る")
        .shiori_probe()
        .clone()
}

fn cut_when_held(handle: ScriptedShioriHandle, probe: ShioriProbe) -> JoinHandle<bool> {
    thread::spawn(move || {
        let held = wait_until(
            "偽の SHIORI の固まり",
            Progress::Count(&|| handle.call_count()),
            || handle.holding(),
        )
        .is_ok();
        if held {
            probe.cut_now();
        }
        held
    })
}

fn system_pair() -> Vec<(String, String)> {
    vec![
        ("OnCloseAll".to_owned(), "system".to_owned()),
        ("OnClose".to_owned(), "system".to_owned()),
    ]
}

#[test]
fn each_seat_gets_on_close_all_then_on_close_in_order_and_the_mark_is_cleared() {
    let (mut rig, _a, _b) = pair(ghost("A"), ghost("B"));

    let ((), events) = capture(|| end_session(&mut rig.world, WIDE));

    let observed = (
        close_notifies(&rig, "A"),
        close_notifies(&rig, "B"),
        named(&events, "seat_shut_down", "ghost"),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("os_session_end_done"))
            .count(),
        memory(&rig).0,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            system_pair(),
            system_pair(),
            vec!["A".to_owned(), "B".to_owned()],
            1,
            None
        ),
        "{events:?}"
    );
}

#[test]
fn a_cut_seat_alone_stays_in_the_mark_and_is_logged_by_name() {
    let (mut rig, _a, b) = pair(ghost("A"), held("B"));
    let cutter = cut_when_held(rig.handle("B"), probe(&rig, b));

    let ((), events) = capture(|| end_session(&mut rig.world, WIDE));

    let observed = (
        cutter.join().expect("補助のスレッドは panic しない"),
        named(&events, "seat_shiori_cut", "ghost"),
        event_field(&events, "session_mark_kept", "reason"),
        memory(&rig).0,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            true,
            vec!["B".to_owned()],
            Some("session_end_deadline".to_owned()),
            Some("B".to_owned())
        ),
        "{events:?}"
    );
}

/// 期限は全部の席で 1 つ: 過ぎた期限で始めると 2 席とも待たずに打ち切る（席ごとに数え直せば上限まで固まる）。
#[test]
fn one_deadline_is_shared_by_every_seat() {
    let (mut rig, _a, _b) = pair(held("A"), held("B"));
    let started = Instant::now()
        .checked_sub(WIDE)
        .expect("起動から上限より長く経っている");

    let begun = Instant::now();
    let ((), events) = capture(|| {
        end_session_from(
            &mut rig.world,
            WaitBudget {
                started,
                limit: WIDE,
            },
        )
        .expect("1 通目")
        .done()
    });
    let took = begun.elapsed();

    let observed = (
        named(&events, "seat_shiori_cut", "ghost"),
        memory(&rig).0,
        took < WIDE,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            vec!["A".to_owned(), "B".to_owned()],
            Some("A|B".to_owned()),
            true
        ),
        "{events:?}"
    );
}

#[test]
fn a_seat_still_reaping_past_the_deadline_stays_in_the_mark() {
    let mut rig = rig(vec![("A", ghost("A"))]);
    rig.boot("A");
    assert!(pump(&mut rig, |rig| booted(rig, "A")));
    assert!(rig.shutdown(), "A を降ろせる");
    let (gone, _) = GhostSeatIndex::allocate(
        &mut rig.world,
        areka_placement::seat::GhostSeatNames {
            name: "X".to_owned(),
            sakura_name: String::new(),
        },
    );
    let (release, blocked) = mpsc::channel::<()>();
    let mut reaper = SeatReaper::default();
    reaper.reap_with(gone, "X".to_owned(), move || {
        let _ = blocked.recv();
        Ok(())
    });
    rig.world.insert_non_send(reaper);
    rig.world
        .get_resource_or_init::<SeatClosing>()
        .begin_reaping(gone, "X".to_owned());

    let ((), events) = capture(|| {
        end_session_from(
            &mut rig.world,
            WaitBudget {
                started: Instant::now(),
                limit: NARROW,
            },
        )
        .expect("1 通目")
        .done()
    });
    let _ = release.send(());

    assert_eq!(
        (named(&events, "seat_down_cut", "ghost"), memory(&rig).0),
        (vec!["X".to_owned()], Some("X".to_owned())),
        "{events:?}"
    );
}

#[test]
fn after_the_startup_seat_goes_down_the_rest_lead_the_end() {
    let (mut rig, a, b) = pair(ghost("A"), ghost("B"));
    request_close(&mut rig.world, a, 0);
    assert!(
        pump(&mut rig, |rig| !seats(rig).contains(&a)),
        "A が降りない"
    );
    let lead = lead_seat(&rig.world);

    let ((), events) = capture(|| end_session(&mut rig.world, WIDE));

    let observed = (
        lead,
        named(&events, "seat_shut_down", "ghost"),
        memory(&rig),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (Some(b), vec!["B".to_owned()], (None, Some("B".to_owned()))),
        "{events:?}"
    );
}

/// 終わりを起こした席が名前の読み手でも、倒れた旗はどの席が倒れても読む。
#[test]
fn the_fallback_flag_is_read_from_every_seat_not_only_the_lead() {
    let mut rig = rig(vec![("A", FakeShiori::WiringFail), ("B", ghost("B"))]);
    rig.boot("A");
    let dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::Startup).expect("2 体目");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");
    rig.world.insert_resource(crate::ghost_quit::QuitSeat(b));
    let lead = lead_seat(&rig.world);

    let ((), events) = capture(|| end_session(&mut rig.world, WIDE));

    let observed = (lead, event_field(&events, "session_mark_kept", "reason"));
    finish(&mut rig);
    assert_eq!(
        observed,
        (Some(b), Some("logsink_fallback".to_owned())),
        "{events:?}"
    );
}
