use std::any::TypeId;
use std::sync::Mutex;

use areka_interface::layer_notice::{
    LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe, tell, tick_running, unsettled,
};
use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{
    ApplyDeferred, LogLevel, ScheduleBuildSettings, ScheduleLabel, Schedules,
};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;
use wintf::ecs::widget::text::update_typewriters;
use wintf::ecs::world::{FrameCount, tick_waker::testing};
use wintf::ecs::{FrameFinalize, Input, Update};

use super::{drain_after_frame, drain_at_tick_head, drain_before_frame, drain_layer_notices};
use crate::frame::frame_system;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

#[derive(Resource, Default)]
struct Trace(Vec<&'static str>);

fn trace(world: &mut World, what: &'static str) {
    world.resource_mut::<Trace>().0.push(what);
}

fn first() -> LayerNotice {
    LayerNotice::SeatSteady { seat: SEAT }
}

fn second() -> LayerNotice {
    LayerNotice::ExitStarted
}

fn registered_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.init_resource::<Trace>();
    world.insert_resource(FrameCount(0));
    crate::register_frame_system(&mut world);
    world
}

fn add_receiver(
    world: &mut World,
    order: LayerNoticeOrder,
    mut on_notice: impl FnMut(&mut World, LayerNotice) + Send + Sync + 'static,
) {
    let rx = Mutex::new(subscribe(world));
    let receive = move |world: &mut World| {
        let notices: Vec<_> = rx.lock().expect("受信端").try_iter().collect();
        for notice in notices {
            on_notice(world, notice);
        }
    };
    world
        .resource_mut::<Schedules>()
        .add_systems(LayerNoticeDrain, receive.in_set(order));
}

fn world_with_receiver(
    on_notice: impl FnMut(&mut World, LayerNotice) + Send + Sync + 'static,
) -> World {
    let mut world = registered_world();
    add_receiver(&mut world, LayerNoticeOrder::Session, on_notice);
    world
}

fn tick(world: &mut World) {
    world.resource_mut::<FrameCount>().0 += 1;
    let _ = world.try_run_schedule(Input);
    let _ = world.try_run_schedule(Update);
    let _ = world.try_run_schedule(FrameFinalize);
}

fn events_named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

/// 段を曖昧さなしに組み、bevy が挟む同期点を除いて、走る順の型を返す（順の決まっていない排他の系が在れば落ちる）。
fn run_order(world: &mut World, label: impl ScheduleLabel) -> Vec<TypeId> {
    let mut schedule = world
        .resource_mut::<Schedules>()
        .remove(label)
        .expect("段が在る");
    schedule.set_build_settings(ScheduleBuildSettings {
        ambiguity_detection: LogLevel::Error,
        ..Default::default()
    });
    schedule
        .initialize(world)
        .expect("曖昧さなしに組める（系の順が全部決まっている）");
    schedule
        .systems()
        .expect("組んだ後は実行順を読める")
        .map(|(_, system)| system.system_type())
        .filter(|id| *id != TypeId::of::<ApplyDeferred>())
        .collect()
}

fn type_of<M>(system: impl IntoSystem<(), (), M>) -> TypeId {
    IntoSystem::into_system(system).system_type()
}

#[test]
fn a_notice_told_by_a_receiver_is_delivered_in_the_same_call() {
    let _guard = testing::lock();
    let mut world = world_with_receiver(|world, notice| match notice {
        LayerNotice::SeatSteady { .. } => {
            trace(world, "first");
            tell(world, second());
        }
        _ => trace(world, "second"),
    });
    tell(&world, first());
    drain_layer_notices(&mut world);
    assert_eq!(world.resource::<Trace>().0, ["first", "second"]);
    assert_eq!(unsettled(&world), None);
}

#[test]
fn receivers_run_from_the_lower_layer_up() {
    let _guard = testing::lock();
    let mut world = registered_world();
    for (order, name) in [
        (LayerNoticeOrder::Body, "body"),
        (LayerNoticeOrder::Input, "input"),
        (LayerNoticeOrder::Session, "session"),
    ] {
        add_receiver(&mut world, order, move |world, _| trace(world, name));
    }
    tell(&world, first());
    drain_layer_notices(&mut world);
    assert_eq!(world.resource::<Trace>().0, ["input", "session", "body"]);
}

#[test]
fn an_endless_chain_stops_after_eight_rounds_with_an_error() {
    let _guard = testing::lock();
    let mut world = world_with_receiver(|world, _| {
        trace(world, "round");
        tell(world, first());
    });
    tell(&world, first());
    let ((), events) = capture(|| drain_layer_notices(&mut world));
    assert_eq!(world.resource::<Trace>().0.len(), 8);
    let logged = events_named(&events, "layer_notice_drain_not_settled");
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].level, tracing::Level::ERROR);
    assert!(unsettled(&world).is_some(), "残りは次の刻みの頭が拾う");
}

#[test]
fn the_drains_sit_at_the_head_of_input_and_around_the_frame_system() {
    let mut world = registered_world();
    {
        let mut schedules = world.resource_mut::<Schedules>();
        schedules.add_systems(Input, drain_task_pool_commands);
        schedules.add_systems(Update, update_typewriters);
    }
    assert_eq!(
        run_order(&mut world, Input),
        [
            type_of(drain_at_tick_head),
            type_of(drain_task_pool_commands)
        ]
    );

    assert_eq!(
        run_order(&mut world, Update),
        [
            type_of(update_typewriters),
            type_of(drain_before_frame),
            type_of(frame_system),
            type_of(drain_after_frame),
        ]
    );
}

#[test]
fn a_notice_left_from_before_the_tick_is_reported_and_still_handled() {
    let _guard = testing::lock();
    let mut world = world_with_receiver(|world, _| trace(world, "handled"));
    tell(&world, first());
    tell(&world, first());
    let ((), events) = capture(|| tick(&mut world));
    let logged = events_named(&events, "layer_notice_left_undrained");
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].level, tracing::Level::ERROR);
    assert_eq!(logged[0].field("count"), Some("2"));
    assert_eq!(logged[0].field("since_frame"), Some("0"));
    assert_eq!(logged[0].field("frame"), Some("1"));
    assert_eq!(world.resource::<Trace>().0, ["handled", "handled"]);
    assert_eq!(unsettled(&world), None);
}

#[test]
fn a_notice_told_in_input_before_or_after_the_head_is_not_reported() {
    let mut world = world_with_receiver(|world, _| trace(world, "handled"));
    let send = |world: &mut World| tell(world, first());
    let send_later = |world: &mut World| tell(world, first());
    world.resource_mut::<Schedules>().add_systems(
        Input,
        (
            send.before(drain_at_tick_head),
            send_later.after(drain_at_tick_head),
        ),
    );
    let ((), events) = capture(|| tick(&mut world));
    assert!(events_named(&events, "layer_notice_left_undrained").is_empty());
    assert_eq!(world.resource::<Trace>().0, ["handled", "handled"]);
}

#[test]
fn asking_for_a_drain_inside_the_tick_waits_for_the_one_before_the_frame_system() {
    let mut world = world_with_receiver(|world, _| trace(world, "handled"));
    let send_and_ask = |world: &mut World| {
        tell(world, first());
        drain_layer_notices(world);
        trace(world, "asked");
    };
    let before_frame = |world: &mut World| trace(world, "frame");
    {
        let mut schedules = world.resource_mut::<Schedules>();
        schedules.add_systems(Input, send_and_ask.after(drain_at_tick_head));
        schedules.add_systems(
            Update,
            before_frame.after(drain_before_frame).before(frame_system),
        );
    }
    tick(&mut world);
    assert_eq!(world.resource::<Trace>().0, ["asked", "handled", "frame"]);
}

#[test]
fn asking_for_a_drain_inside_a_receiver_does_not_nest() {
    let _guard = testing::lock();
    let mut world = world_with_receiver(|world, notice| match notice {
        LayerNotice::SeatSteady { .. } => {
            tell(world, second());
            drain_layer_notices(world);
            trace(world, "first done");
        }
        _ => trace(world, "second"),
    });
    tell(&world, first());
    drain_layer_notices(&mut world);
    assert_eq!(world.resource::<Trace>().0, ["first done", "second"]);

    tell(&world, second());
    drain_layer_notices(&mut world);
    assert_eq!(world.resource::<Trace>().0.last(), Some(&"second"));
    assert_eq!(world.resource::<Trace>().0.len(), 3, "次の呼び出しは回る");
}

#[test]
fn the_frame_system_reads_what_the_receiver_of_an_input_notice_wrote() {
    let mut world = world_with_receiver(|world, _| {
        world
            .get_non_send::<wintf::AppExit>()
            .expect("終了の受け口")
            .request_exit();
    });
    world.insert_non_send(wintf::AppExit::new());
    let send = |world: &mut World| tell(world, first());
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, send.after(drain_at_tick_head));
    let ((), events) = capture(|| tick(&mut world));
    assert_eq!(
        events_named(&events, "frame_phases_skipped_after_exit").len(),
        1,
        "毎フレームの相が、受け手の書いた終了の指示を読んでいない"
    );
}

#[test]
fn a_notice_told_by_the_frame_system_is_handled_in_the_same_update() {
    let mut world = world_with_receiver(|world, _| trace(world, "handled"));
    let send = |world: &mut World| tell(world, first());
    world
        .resource_mut::<Schedules>()
        .add_systems(Update, send.after(frame_system).before(drain_after_frame));
    world.resource_mut::<FrameCount>().0 += 1;
    world.run_schedule(Update);
    assert_eq!(world.resource::<Trace>().0, ["handled"]);
}

#[test]
fn between_ticks_the_tick_is_over_even_for_a_late_subscriber() {
    let _guard = testing::lock();
    let mut world = registered_world();
    tick(&mut world);
    tick(&mut world);
    add_receiver(&mut world, LayerNoticeOrder::Body, |world, _| {
        trace(world, "handled")
    });
    assert!(!tick_running(&world));
    tell(&world, first());
    drain_layer_notices(&mut world);
    assert_eq!(world.resource::<Trace>().0, ["handled"]);
}
