use bevy_ecs::world::World;

use super::board::test_support::{board_on, seats};
use super::*;

/// 席の（隠している・門が在る・イベントを止めている）。
fn answers(world: &World, seat: GhostSeatId) -> [bool; 3] {
    [
        is_hidden(world, seat),
        is_gated(world, seat),
        withholds_events(world, seat),
    ]
}

#[test]
fn a_world_without_the_board_hides_and_withholds_nothing() {
    assert_eq!(answers(&World::new(), seats(1)[0]), [false; 3]);
}

/// 門の無い席は、交代モードが入で表示中でなくても隠さない。
#[test]
fn only_a_gated_seat_that_is_not_displayed_is_hidden() {
    let ids = seats(3);
    let (board, _) = board_on::<2>();
    let mut world = World::new();
    world.insert_resource(SwapBoard(Arc::new(Mutex::new(board))));
    assert_eq!(answers(&world, ids[0]), [false, true, false], "表示中");
    assert_eq!(answers(&world, ids[1]), [true, true, false], "隠れている");
    assert_eq!(answers(&world, ids[2]), [false; 3], "門が無い");
}

#[test]
fn a_hidden_seat_with_a_waiting_script_withholds_events() {
    let ids = seats(2);
    let mut world = World::new();
    world.insert_resource(SwapBoard::withholding_for_test(ids[1]));
    assert_eq!(answers(&world, ids[1]), [true; 3]);
    assert_eq!(answers(&world, ids[0]), [false; 3]);
}
