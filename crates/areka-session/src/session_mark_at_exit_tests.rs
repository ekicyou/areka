//! 終わりの決めで止まった最後の席を起動中の印から外す始末のテスト。

use std::path::PathBuf;

use areka_kanade::{KanadeStopCause, KanadeStopped, ShioriFaultKind};
use areka_placement::seat::GhostSeatId;
use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::boot_resolve::{read_last_ghost, read_session_mark};
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig};
use crate::seat_roster::tests::seats;
use crate::session_end::test_support::fault;
use areka_interface::exit::{ExitOrigin, FirstExit};

type Memory = (Option<String>, Option<String>);

struct Desk {
    _tmp: TempPath,
    world: World,
    app: PathBuf,
    seat: GhostSeatId,
}

impl Desk {
    /// `folders` を定常まで起こし、最後の 1 体の前を「すべて終了」で先に止めた World。
    fn new(label: &str, folders: &[&str], argv_session: bool) -> Self {
        let tmp = TempPath::under_target(label);
        let root = areka_ghost::BasewareRoot::new(tmp.child("root"));
        let mut world = World::new();
        let mut ctx = crate::ghost_switch_test_support::boot_context(&root, folders[0]);
        ctx.argv_session = argv_session;
        let app = ctx.app_profile_dir.clone();
        world.insert_resource(ctx);
        let ids = seats(folders.len());
        seat_roster::update(&mut world, |roster, dir| {
            for (folder, &seat) in folders.iter().zip(&ids) {
                roster.add(dir, folder)?;
                roster.bind(folder, seat);
                roster.running(dir, seat)?;
            }
            for &seat in &ids[..ids.len() - 1] {
                roster.end_in_all(dir, seat)?;
            }
            Ok(())
        });
        let seat = *ids.last().expect("席");
        Self {
            _tmp: tmp,
            world,
            app,
            seat,
        }
    }

    fn memory(&self) -> Memory {
        (read_session_mark(&self.app), read_last_ghost(&self.app))
    }

    fn stop(&mut self, cause: KanadeStopCause) -> Vec<CapturedEvent> {
        let stopped = KanadeStopped {
            cause,
            handoff: None,
            closing_script: None,
        };
        let seat = self.seat;
        let ((), events) =
            capture(|| crate::ghost_quit::quit_without_reservation(&mut self.world, seat, stopped));
        events
    }

    fn settle(&mut self, end: Teardown) -> (MarkVerdict, Vec<CapturedEvent>) {
        let mark = MarkInputs {
            app_profile_dir: self.app.clone(),
            argv_session: self.world.resource::<BootContext>().argv_session,
            first: self.world.get_resource::<FirstExit>().map(|f| f.0.clone()),
            logsink_fallback: false,
        };
        let mut roster = self.world.remove_resource::<SeatRoster>();
        let ((verdict, failed), events) =
            capture(|| settle_session_mark(&mark, &end, roster.as_mut()));
        assert_eq!(failed, None, "{events:?}");
        (verdict, events)
    }
}

fn some(mark: &str, last: &str) -> Memory {
    (Some(mark.to_owned()), Some(last.to_owned()))
}

fn ended_skipped(events: &[CapturedEvent]) -> (usize, usize) {
    (
        count_event(events, "session_mark_ended_at_exit"),
        count_event(events, "session_mark_end_at_exit_skipped"),
    )
}

fn clean() -> Teardown {
    Teardown {
        run_ok: true,
        unclean: Vec::new(),
    }
}

#[test]
fn a_clean_last_stop_takes_the_seat_off_the_mark_before_teardown() {
    let mut desk = Desk::new("mark-at-exit-clean", &["a"], false);
    assert_eq!(desk.memory(), some("a", "a"));
    let events = desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(ended_skipped(&events), (1, 0), "{events:?}");
    assert_eq!(desk.memory(), (None, Some("a".to_owned())));
}

#[test]
fn the_taken_off_log_names_the_seat_the_ghost_and_the_origin() {
    let mut desk = Desk::new("mark-at-exit-log", &["a"], false);
    let events = desk.stop(KanadeStopCause::CloseSilent);
    let ended = events
        .iter()
        .find(|e| e.field_str("event") == Some("session_mark_ended_at_exit"))
        .expect("外した記録");
    assert_eq!(ended.field("seat"), Some(desk.seat.to_string().as_str()));
    assert!(ended.field_str("ghost").is_some(), "{ended:?}");
    assert!(
        ended
            .field("origin")
            .is_some_and(|o| o.contains("CloseSilent")),
        "{ended:?}"
    );
    let written: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("roster_written"))
        .filter_map(|e| e.field("running"))
        .collect();
    assert_eq!(written, vec![""], "書いた後の印の値: {events:?}");
}

#[test]
fn a_fault_last_stop_leaves_the_mark_for_teardown() {
    let mut desk = Desk::new("mark-at-exit-fault", &["a"], false);
    let events = desk.stop(KanadeStopCause::Fault(fault(
        ShioriFaultKind::ConnectFailed,
    )));
    assert_eq!(ended_skipped(&events), (0, 1), "{events:?}");
    assert_eq!(desk.memory(), some("a", "a"));
}

#[test]
fn an_earlier_fault_origin_keeps_a_later_clean_stop_on_the_mark() {
    let mut desk = Desk::new("mark-at-exit-first-fault", &["a"], false);
    let origin = ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault(
        ShioriFaultKind::ConnectFailed,
    )));
    desk.world.insert_resource(FirstExit(origin));
    let events = desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(ended_skipped(&events), (0, 1), "{events:?}");
    assert_eq!(desk.memory(), some("a", "a"));
}

#[test]
fn an_argv_session_writes_nothing_at_the_exit_decision() {
    let mut desk = Desk::new("mark-at-exit-argv", &["a"], true);
    let events = desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(ended_skipped(&events), (0, 1), "{events:?}");
    assert_eq!(count_event(&events, "roster_written"), 0, "{events:?}");
    assert_eq!(desk.memory(), (None, None));
}

#[test]
fn a_read_only_run_withholds_the_write_and_reports_nothing_taken_off() {
    let mut desk = Desk::new("mark-at-exit-readonly", &["a"], false);
    let guard = WithholdGuard::under(&desk.app);
    let events = desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(ended_skipped(&events), (0, 0), "{events:?}");
    assert_eq!(count_event(&events, "roster_withheld"), 1, "{events:?}");

    let (verdict, events) = desk.settle(clean());
    assert_eq!(verdict, MarkVerdict::Clear);
    assert_eq!(
        count_event(&events, "session_mark_clear_withheld"),
        1,
        "{events:?}"
    );
    drop(guard);
    assert_eq!(desk.memory(), some("a", "a"), "置き場は書かれない");
}

#[test]
fn a_seat_already_removed_before_the_stop_is_not_reported_as_taken_off() {
    let mut desk = Desk::new("mark-at-exit-removed", &["a"], false);
    let seat = desk.seat;
    seat_roster::update(&mut desk.world, |roster, dir| {
        roster.remove_clean(dir, seat)
    });
    let events = desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(ended_skipped(&events), (0, 0), "{events:?}");
    assert_eq!(desk.memory(), (None, Some("a".to_owned())));
}

#[test]
fn a_clean_teardown_keeps_the_seat_off_the_mark() {
    let mut desk = Desk::new("mark-at-exit-settle-clean", &["a", "b"], false);
    desk.stop(KanadeStopCause::CloseSilent);
    assert_eq!(desk.memory(), (None, Some("a|b".to_owned())));
    let (verdict, events) = desk.settle(clean());
    assert_eq!(verdict, MarkVerdict::Clear);
    assert_eq!(
        count_event(&events, "session_mark_cleared"),
        1,
        "{events:?}"
    );
    assert_eq!(desk.memory(), (None, Some("a|b".to_owned())));
}

#[test]
fn an_unclean_teardown_puts_the_seat_back_on_the_mark() {
    let mut desk = Desk::new("mark-at-exit-settle-unclean", &["a", "b"], false);
    desk.stop(KanadeStopCause::CloseSilent);
    let seat = desk.seat;
    let (verdict, events) = desk.settle(Teardown {
        run_ok: true,
        unclean: vec![(seat, "unload_failed")],
    });
    assert_eq!(verdict, MarkVerdict::Clear);
    assert_eq!(count_event(&events, "session_mark_kept"), 1, "{events:?}");
    assert_eq!(desk.memory(), some("b", "a"));
}

#[test]
fn a_failed_message_loop_restores_the_mark_and_the_last_list_as_before() {
    let mut desk = Desk::new("mark-at-exit-settle-run-failed", &["a", "b"], false);
    let before = desk.memory();
    assert_eq!(before, some("b", "a|b"));
    desk.stop(KanadeStopCause::CloseSilent);
    let (verdict, events) = desk.settle(Teardown {
        run_ok: false,
        unclean: Vec::new(),
    });
    assert_eq!(verdict, MarkVerdict::Keep("run_failed"));
    assert_eq!(count_event(&events, "session_mark_kept"), 1, "{events:?}");
    assert_eq!(desk.memory(), before);
}

#[test]
fn an_escape_leaves_the_mark_until_teardown() {
    let mut desk = Desk::new("mark-at-exit-escape", &["a"], false);
    let ((), events) = capture(|| {
        areka_runtime::app_exit::quit_app(&mut desk.world, ExitOrigin::Escape);
    });
    assert_eq!(ended_skipped(&events), (0, 0), "{events:?}");
    assert_eq!(count_event(&events, "roster_written"), 0, "{events:?}");
    assert_eq!(desk.memory(), some("a", "a"));

    let (verdict, events) = desk.settle(clean());
    assert_eq!(verdict, MarkVerdict::Clear);
    assert_eq!(
        count_event(&events, "session_mark_cleared"),
        1,
        "{events:?}"
    );
    assert_eq!(desk.memory(), (None, Some("a".to_owned())));
}

#[test]
fn a_seat_fallen_to_the_log_sink_keeps_the_mark_at_the_exit_decision() {
    let mut rig = SwitchRig::new(vec![("A", FakeShiori::WiringFail)]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.boot("A");
    let seat = first_seat(&rig.world).expect("席");
    let before = (
        read_session_mark(&rig.app_dir()),
        read_last_ghost(&rig.app_dir()),
    );
    let stopped = KanadeStopped {
        cause: KanadeStopCause::CloseSilent,
        handoff: None,
        closing_script: None,
    };
    let ((), events) =
        capture(|| crate::ghost_quit::quit_without_reservation(&mut rig.world, seat, stopped));
    let after = (
        read_session_mark(&rig.app_dir()),
        read_last_ghost(&rig.app_dir()),
    );
    crate::seat_closing::stop_tests::finish(&mut rig);
    assert_eq!(ended_skipped(&events), (0, 1), "{events:?}");
    assert!(before.0.is_some(), "起こした席は印に在る: {before:?}");
    assert_eq!(after, before);
}
