use areka_kanade::{KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind};
use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::*;

use super::{silent_close, treats_as_close};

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
    assert!(!treats_as_close(
        &KanadeStopCause::CloseSilent,
        true,
        false,
        true
    ));
    assert!(!treats_as_close(
        &KanadeStopCause::Forced,
        true,
        false,
        true
    ));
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
