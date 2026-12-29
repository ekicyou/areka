use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use bevy_ecs::world::World;

use super::{CloseScope, SeatClosing, seat_leaving};
use crate::exit::{ExitOrigin, FirstExit};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

#[test]
fn an_accepted_seat_is_released_once_with_its_scope() {
    let mut closing = SeatClosing::default();
    assert_eq!(closing.helper_gone_at_accept(SEAT), None);

    closing.accept(SEAT, CloseScope::All, true);
    assert!(closing.contains(SEAT));
    assert_eq!(closing.helper_gone_at_accept(SEAT), Some(true));

    assert_eq!(closing.release(SEAT), Some(CloseScope::All));
    assert!(!closing.contains(SEAT));
    assert_eq!(closing.release(SEAT), None);
}

#[test]
fn a_seat_going_down_in_the_background_is_taken_once_with_its_folder() {
    let mut closing = SeatClosing::default();
    closing.begin_reaping(SEAT, "A".to_owned());
    assert_eq!(closing.take_reaped(SEAT), Some("A".to_owned()));
    assert_eq!(closing.take_reaped(SEAT), None);

    closing.begin_reaping(SEAT, "B".to_owned());
    assert_eq!(closing.take_all_reaping(), vec![(SEAT, "B".to_owned())]);
    assert!(closing.take_all_reaping().is_empty());
}

#[test]
fn the_marks_of_the_whole_end_are_independent() {
    let mut closing = SeatClosing::default();
    assert_eq!((closing.close_all(), closing.app_ending()), (None, false));
    closing.begin_close_all(SEAT, 1);
    assert_eq!(
        (closing.close_all(), closing.app_ending()),
        (Some((SEAT, 1)), false)
    );
    closing.begin_app_ending();
    assert!(closing.app_ending());
}

#[test]
fn a_seat_is_leaving_when_it_closes_or_the_app_ends() {
    let leaving = |start: fn(&mut World)| {
        let mut world = World::new();
        let seats = ["A", "B"].map(|name| {
            let names = GhostSeatNames {
                name: name.to_owned(),
                sakura_name: String::new(),
            };
            GhostSeatIndex::allocate(&mut world, names).0
        });
        assert_eq!(seats[0], SEAT);
        start(&mut world);
        seats.map(|seat| seat_leaving(&world, seat))
    };
    assert_eq!(leaving(|_| {}), [false, false], "状態が無い");
    assert_eq!(
        leaving(|w| w.insert_resource(SeatClosing::default())),
        [false, false],
        "何も始まっていない"
    );
    assert_eq!(
        leaving(|w| {
            w.get_resource_or_init::<SeatClosing>()
                .accept(SEAT, CloseScope::One, false)
        }),
        [true, false],
        "止まりかけの席だけ"
    );
    assert_eq!(
        leaving(|w| w.get_resource_or_init::<SeatClosing>().begin_app_ending()),
        [true, true],
        "アプリの終わり"
    );
    assert_eq!(
        leaving(|w| w.insert_resource(FirstExit(ExitOrigin::Escape))),
        [true, true],
        "終了の指示だけが在る"
    );
}
