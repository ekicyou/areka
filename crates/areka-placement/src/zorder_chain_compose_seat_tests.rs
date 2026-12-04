//! 2 つの席の鎖を席の鍵で分けて出す試験。

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::window::{ChainEntry, ChainPlan, ZOrderChainKey, ZOrderChainPlan};

use super::publish_chain_plan;
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn chain(members: &[Entity]) -> ChainPlan {
    ChainPlan {
        members: members.to_vec(),
        ..ChainPlan::default()
    }
}

/// 適用系が読み終えた後の状態（印を全部下ろす）。
fn consume(world: &mut World) {
    let mut receiver = world.resource_mut::<ZOrderChainPlan>();
    receiver.dirty = false;
    for entry in receiver.chains.values_mut() {
        entry.dirty = false;
    }
}

fn entry(world: &World, seat: GhostSeatId) -> Option<ChainEntry> {
    world
        .resource::<ZOrderChainPlan>()
        .chains
        .get(&seat.chain_key())
        .cloned()
}

fn two_seats_published() -> (World, GhostSeatId, GhostSeatId, [Entity; 4]) {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    let w = [(); 4].map(|()| world.spawn_empty().id());
    publish_chain_plan(&mut world, a, Some(chain(&[w[0], w[1]])));
    publish_chain_plan(&mut world, b, Some(chain(&[w[2], w[3]])));
    consume(&mut world);
    (world, a, b, w)
}

#[test]
fn reordering_seat_a_chain_leaves_seat_b_chain_untouched() {
    let (mut world, a, b, w) = two_seats_published();
    let b_before = entry(&world, b);

    publish_chain_plan(&mut world, a, Some(chain(&[w[1], w[0]])));

    let keys: Vec<ZOrderChainKey> = world
        .resource::<ZOrderChainPlan>()
        .chains
        .keys()
        .copied()
        .collect();
    assert_eq!(
        (
            keys,
            entry(&world, a).map(|e| (e.plan.members, e.dirty)),
            entry(&world, b),
            world.resource::<ZOrderChainPlan>().dirty,
        ),
        (
            vec![a.chain_key(), b.chain_key()],
            Some((vec![w[1], w[0]], true)),
            b_before,
            true,
        ),
        "(鍵, A の鎖と印, B の鎖, 受け口の印)"
    );
}

#[test]
fn republishing_the_same_chain_raises_no_flag() {
    let (mut world, a, _b, w) = two_seats_published();

    publish_chain_plan(&mut world, a, Some(chain(&[w[0], w[1]])));

    assert_eq!(
        (
            entry(&world, a).map(|e| e.dirty),
            world.resource::<ZOrderChainPlan>().dirty,
        ),
        (Some(false), false),
        "(A の鎖の印, 受け口の印)"
    );
}

#[test]
fn seats_take_distinct_chain_keys() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    assert_ne!(a.chain_key(), b.chain_key());
}
