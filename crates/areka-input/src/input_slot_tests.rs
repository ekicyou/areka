//! 組の系が、`Input` の決めた位置で走ることを確かめるテスト。

use bevy_ecs::schedule::{IntoSystemSet, NodeId};
use bevy_ecs::system::{IntoSystem, System};
use wintf::ecs::world::EcsWorld;

use super::*;

fn watch_slot(_: &mut World) {}
fn first_slot(_: &mut World) {}
fn second_slot(_: &mut World) {}

fn add_slot_systems(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        (
            watch_slot.in_set(InputSlot::AfterCharWatch),
            first_slot.in_set(InputSlot::BeforeChoiceDrain),
            second_slot.in_set(InputSlot::AfterBalloonLeave),
        ),
    );
}

/// 走った順だけでは、名前の指定を外しても偶然同じ順に並べば通るので、指定そのものも見る。
#[test]
fn the_slot_after_the_char_watch_is_named_between_the_watch_and_the_dispatch() {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    crate::char_watch::register_char_watch(world);
    register_input_slots(world);

    let schedules = world.resource::<Schedules>();
    let graph = schedules.get(Input).expect("Input の段が在る").graph();
    let key = |set| NodeId::Set(graph.system_sets.get_key(set).expect("組が在る"));
    let slot = key(InputSlot::AfterCharWatch.intern());
    let watch = key(IntoSystemSet::into_system_set(char_watch).intern());
    let dispatch = key(IntoSystemSet::into_system_set(dispatch_pointer_events).intern());
    let named = |a, b| graph.dependency().graph().contains_edge(a, b);
    assert_eq!([named(watch, slot), named(slot, dispatch)], [true; 2]);
}

/// 組の系は、入力の系より先に登録しても後に登録しても、見張り → 見張りの後の組 → 配送 → 1 つ目の組 → 入力の 3 つの系 → 2 つ目の組の順に走る。
#[test]
fn slot_systems_run_around_the_three_input_systems() {
    for slots_first in [true, false] {
        let mut ecs = EcsWorld::new();
        let world = ecs.world_mut();
        if slots_first {
            add_slot_systems(world);
        }
        crate::balloon::register_balloon_leave_system(world);
        crate::shell_box_handler::register_box_leave_system(world);
        crate::choice_drain::register_choice_drain(world);
        crate::char_watch::register_char_watch(world);
        register_input_slots(world);
        if !slots_first {
            add_slot_systems(world);
        }

        world.run_schedule(Input);

        let schedules = world.resource::<Schedules>();
        let input = schedules.get(Input).expect("Input の段が在る");
        let mut ran: Vec<_> = input
            .systems()
            .expect("1 回回したので組めている")
            .map(|(_, system)| (system.get_last_run().get(), system.system_type()))
            .collect();
        ran.sort_by_key(|(tick, _)| *tick);
        let at = |system| {
            ran.iter()
                .position(|(_, ty)| *ty == system)
                .expect("載っている")
        };
        let three = [
            at(IntoSystem::into_system(drain_choice_selections).system_type()),
            at(IntoSystem::into_system(clear_box_hover_on_leave).system_type()),
            at(IntoSystem::into_system(clear_balloon_hover_on_leave).system_type()),
        ];
        let order = [
            at(IntoSystem::into_system(char_watch).system_type()),
            at(IntoSystem::into_system(watch_slot).system_type()),
            at(IntoSystem::into_system(dispatch_pointer_events).system_type()),
            at(IntoSystem::into_system(first_slot).system_type()),
            three.into_iter().min().expect("3 つ在る"),
            three.into_iter().max().expect("3 つ在る"),
            at(IntoSystem::into_system(second_slot).system_type()),
        ];
        assert!(
            order.is_sorted(),
            "(見張り, 見張りの後の組, 配送, 1 つ目の組, 3 つの最初, 3 つの最後, 2 つ目の組) の走った位置 {order:?}（組の系を先に登録: {slots_first}）"
        );
    }
}
