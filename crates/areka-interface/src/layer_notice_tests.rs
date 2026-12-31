use std::sync::mpsc::Receiver;

use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::World;
use wintf::ecs::world::{FrameCount, tick_waker::testing};

use super::{
    LayerNotice, LayerNoticeSubscribers, Unsettled, note_tick_finished, settle, subscribe, tell,
    tick_running, unsettled,
};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn steady() -> LayerNotice {
    LayerNotice::SeatSteady { seat: SEAT }
}

fn received(rx: &Receiver<LayerNotice>) -> Vec<String> {
    rx.try_iter().map(|n| format!("{n:?}")).collect()
}

fn world_at_frame(frame: u32) -> World {
    let mut world = World::new();
    world.insert_resource(FrameCount(frame));
    world
}

#[test]
fn telling_nobody_leaves_no_trace_and_wakes_nothing() {
    let _guard = testing::lock();
    testing::clear();
    let mut world = World::new();
    tell(&world, steady());
    world.init_resource::<LayerNoticeSubscribers>();
    tell(&world, steady());
    assert_eq!(unsettled(&world), None);
    assert!(!testing::woken());
}

#[test]
fn every_subscriber_receives_the_notices_in_the_order_told() {
    let _guard = testing::lock();
    let mut world = World::new();
    let first = subscribe(&mut world);
    let second = subscribe(&mut world);
    let notices = [
        LayerNotice::SeatWindowsChanged { seat: SEAT },
        LayerNotice::SwitchEnded {
            seat: SEAT,
            reached_target: true,
        },
        LayerNotice::ExitStarted,
    ];
    let told: Vec<String> = notices.iter().map(|n| format!("{n:?}")).collect();
    for notice in notices {
        tell(&world, notice);
    }
    assert_eq!(received(&first), told);
    assert_eq!(received(&second), told);
}

#[test]
fn a_dropped_receiver_leaves_the_list() {
    let _guard = testing::lock();
    let mut world = World::new();
    let gone = subscribe(&mut world);
    let kept = subscribe(&mut world);
    drop(gone);
    tell(&world, steady());
    assert_eq!(received(&kept).len(), 1);
    let senders = |world: &World| {
        let subscribers = world.resource::<LayerNoticeSubscribers>();
        subscribers.lock().senders.len()
    };
    assert_eq!(senders(&world), 1);

    settle(&world);
    drop(kept);
    testing::clear();
    tell(&world, steady());
    assert_eq!(senders(&world), 0);
    assert_eq!(unsettled(&world), None);
    assert!(!testing::woken());
}

#[test]
fn unsettled_notices_keep_the_frame_of_the_first_until_settled() {
    let _guard = testing::lock();
    let mut world = world_at_frame(3);
    let _rx = [subscribe(&mut world), subscribe(&mut world)];
    tell(&world, steady());
    world.resource_mut::<FrameCount>().0 = 4;
    tell(&world, steady());
    let expected = |count, since_frame| Some(Unsettled { count, since_frame });
    assert_eq!(unsettled(&world), expected(2, 3));

    settle(&world);
    assert_eq!(unsettled(&world), None);
    tell(&world, steady());
    assert_eq!(unsettled(&world), expected(1, 4));
}

#[test]
fn a_tick_runs_from_the_frame_advance_until_it_is_noted_finished() {
    let mut world = World::new();
    let _rx = subscribe(&mut world);
    note_tick_finished(&world);
    assert!(!tick_running(&world), "FrameCount が無い");

    world.insert_resource(FrameCount(0));
    assert!(!tick_running(&world), "最初の刻みの前");
    world.resource_mut::<FrameCount>().0 = 1;
    assert!(tick_running(&world));
    note_tick_finished(&world);
    assert!(!tick_running(&world));
}

#[test]
fn only_a_notice_told_outside_a_tick_wakes_the_next_one() {
    let _guard = testing::lock();
    let mut world = world_at_frame(1);
    let _rx = subscribe(&mut world);
    testing::clear();
    tell(&world, steady());
    assert!(!testing::woken(), "刻みの中");

    note_tick_finished(&world);
    tell(&world, steady());
    assert!(testing::woken(), "刻みの外");
}
