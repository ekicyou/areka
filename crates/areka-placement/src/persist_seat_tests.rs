//! 位置の記憶の送り口が席ごとに分かれ、ある席の書き込み・消し込みがほかの席の記憶に及ばない檻。

use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::prelude::*;

use super::finalize_save_tests::Store;
use super::{char_pos_entries, forget_entries, persist_entries};
use crate::resolver::PointPx;
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn pos_x(store: &Store) -> Option<String> {
    store
        .load()
        .get(&PersistKey::WindowPos {
            scope: 0,
            axis: Axis::X,
        })
        .cloned()
}

#[test]
fn writing_one_seats_position_does_not_reach_the_other_seats_memory() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    let (store_a, store_b) = (Store::new(), Store::new());
    store_a.wire_seat(&mut world, a);
    store_b.wire_seat(&mut world, b);

    persist_entries(&world, a, char_pos_entries(0, PointPx { x: 1486, y: 353 }));

    assert_eq!(
        (pos_x(&store_a), pos_x(&store_b)),
        (Some("1486".to_owned()), None),
        "(席 A の記憶, 席 B の記憶)"
    );

    persist_entries(&world, b, char_pos_entries(0, PointPx { x: 700, y: 300 }));
    forget_entries(
        &world,
        b,
        vec![PersistKey::WindowPos {
            scope: 0,
            axis: Axis::X,
        }],
    );

    assert_eq!(
        (pos_x(&store_a), pos_x(&store_b)),
        (Some("1486".to_owned()), None),
        "席 B の消し込みが席 A の記憶に及んだ（席 A の記憶, 席 B の記憶）"
    );
    store_a.finish();
    store_b.finish();
}
