use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use bevy_ecs::world::World;
use log_capture_kit::capture;

use super::forget_switch_seat;
use crate::session_end::test_support::reservation;
use areka_interface::switch_in_flight::{SwitchStage, WelcomeAttempt};

#[test]
fn a_dropped_switch_records_its_stage_in_snake_case() {
    let stages = [
        (SwitchStage::SendOff, "send_off"),
        (
            SwitchStage::Welcoming {
                attempt: WelcomeAttempt::Target,
            },
            "welcoming_target",
        ),
        (
            SwitchStage::Welcoming {
                attempt: WelcomeAttempt::Default,
            },
            "welcoming_default",
        ),
        (SwitchStage::CopyWait, "copy_wait"),
    ];
    for (stage, want) in stages {
        let mut world = World::new();
        put_in_seat_map(&mut world, GhostSeatId::FIRST, reservation(stage));

        let ((), events) = capture(|| forget_switch_seat(&mut world, GhostSeatId::FIRST));

        let recorded: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("seat_work_dropped"))
            .map(|e| {
                (
                    e.field_str("kind"),
                    e.field_str("stage"),
                    e.field_str("ghost"),
                )
            })
            .collect();
        assert_eq!(
            recorded,
            vec![(Some("switch"), Some(want), Some("A"))],
            "{events:?}"
        );
    }
}

#[test]
fn forgetting_a_seat_counts_its_unread_call_requests() {
    let mut world = World::new();
    let (tx, rx) = std::sync::mpsc::channel();
    put_in_seat_map(
        &mut world,
        GhostSeatId::FIRST,
        crate::ghost_call_progress::CallRx(rx),
    );
    for name in ["B", "C"] {
        tx.send(areka_runtime::call_cue::CallRequestRaw {
            name: name.into(),
            raise_event: false,
        })
        .unwrap();
    }

    let ((), events) = capture(|| forget_switch_seat(&mut world, GhostSeatId::FIRST));

    let recorded: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_work_dropped"))
        .map(|e| (e.field_str("kind"), e.field("unread")))
        .collect();
    assert_eq!(
        recorded,
        vec![(Some("call_request"), Some("2"))],
        "{events:?}"
    );
    assert!(
        areka_placement::seat::in_seat_map::<crate::ghost_call_progress::CallRx>(
            &world,
            GhostSeatId::FIRST
        )
        .is_none()
    );
}
