use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use bevy_ecs::world::World;
use log_capture_kit::capture;

use super::forget_switch_seat;
use crate::ghost_switch::{SwitchStage, WelcomeAttempt};
use crate::session_end::test_support::reservation;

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
