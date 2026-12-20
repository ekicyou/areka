//! 終わりの決めで止まった最後の席を起動中の印から外す始末のテスト。

use areka_kanade::{KanadeStopCause, KanadeStopped, ShioriFaultKind};
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::boot_resolve::{read_last_ghost, read_session_mark};
use crate::seat_roster::tests::seats;
use crate::session_end::test_support::fault;

fn stop_last_seat(
    label: &str,
    cause: KanadeStopCause,
    removed_first: bool,
) -> (TempPath, usize, usize, Option<String>, Option<String>) {
    let tmp = TempPath::under_target(label);
    let root = areka_ghost::BasewareRoot::new(tmp.child("root"));
    let mut world = World::new();
    world.insert_resource(crate::ghost_switch_test_support::boot_context(&root, "a"));
    let app = world.resource::<BootContext>().app_profile_dir.clone();
    let seat = seats(1)[0];
    seat_roster::update(&mut world, |roster, dir| {
        roster.add(dir, "a")?;
        roster.bind("a", seat);
        roster.running(dir, seat)?;
        if removed_first {
            roster.remove_clean(dir, seat)?;
        }
        Ok(())
    });
    let stopped = KanadeStopped {
        cause,
        handoff: None,
        closing_script: None,
    };
    let ((), events) =
        capture(|| crate::ghost_quit::quit_without_reservation(&mut world, seat, stopped));
    (
        tmp,
        count_event(&events, "session_mark_ended_at_exit"),
        count_event(&events, "session_mark_end_at_exit_skipped"),
        read_session_mark(&app),
        read_last_ghost(&app),
    )
}

#[test]
fn a_clean_last_stop_takes_the_seat_off_the_mark_before_teardown() {
    let (_tmp, ended, skipped, mark, last) =
        stop_last_seat("mark-at-exit-clean", KanadeStopCause::CloseSilent, false);
    assert_eq!((ended, skipped), (1, 0));
    assert_eq!(mark, None, "印から外す");
    assert_eq!(last.as_deref(), Some("a"), "記憶の並びに残す");
}

#[test]
fn a_fault_last_stop_leaves_the_mark_for_teardown() {
    let cause = KanadeStopCause::Fault(fault(ShioriFaultKind::ConnectFailed));
    let (_tmp, ended, skipped, mark, _last) = stop_last_seat("mark-at-exit-fault", cause, false);
    assert_eq!((ended, skipped), (0, 1));
    assert_eq!(mark.as_deref(), Some("a"), "印はそのまま");
}

#[test]
fn a_seat_already_removed_before_the_stop_is_not_reported_as_taken_off() {
    let (_tmp, ended, skipped, mark, last) =
        stop_last_seat("mark-at-exit-removed", KanadeStopCause::CloseSilent, true);
    assert_eq!((ended, skipped), (0, 0));
    assert_eq!(mark, None);
    assert_eq!(last.as_deref(), Some("a"));
}
