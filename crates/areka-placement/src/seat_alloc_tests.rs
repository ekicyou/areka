//! 席の表に載る席の並びを読むとき、8 席までは確保しないこと。

use alloc_count_kit::AllocSession;
use bevy_ecs::world::World;

use super::{GhostSeatId, GhostSeatIndex, GhostSeatNames, put_in_seat_map, seats_in_map};

struct SeatMark;

/// `seats` 席を据えた World で `seats_in_map` を回し、(確保の数, 読めた席の並び) を返す。
fn seats_in_map_allocs(session: &AllocSession, seats: usize) -> (u64, Vec<GhostSeatId>) {
    let mut world = World::new();
    let mut want = Vec::with_capacity(seats);
    for i in 0..seats {
        let names = GhostSeatNames {
            name: format!("g{i}"),
            sakura_name: String::new(),
        };
        let (seat, _) = GhostSeatIndex::allocate(&mut world, names);
        put_in_seat_map(&mut world, seat, SeatMark);
        want.push(seat);
    }
    let mut got = Vec::with_capacity(seats);
    let (empty, tally) = session.window(|| {
        got.extend(seats_in_map::<SeatMark>(&world));
        seats_in_map::<SeatMark>(&world).is_empty()
    });
    assert_eq!(got, want, "{seats} 席: 起きた順に全部読める");
    assert_eq!(empty, seats == 0, "{seats} 席");
    assert_eq!(tally.reallocs, 0, "{seats} 席: {tally:?}");
    (tally.allocs, got)
}

#[test]
fn listing_up_to_eight_seats_allocates_nothing() {
    let session = AllocSession::begin();
    for seats in 0..=8 {
        assert_eq!(seats_in_map_allocs(&session, seats).0, 0, "{seats} 席");
    }
}

#[test]
fn listing_a_ninth_seat_allocates_and_turns_the_seat_cage_red() {
    let session = AllocSession::begin();
    assert_eq!(seats_in_map_allocs(&session, 9).0, 2, "席の表を 2 回読む");
    assert_eq!(seats_in_map_allocs(&session, 11).1.len(), 11);
}
