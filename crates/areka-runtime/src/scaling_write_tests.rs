use super::*;
use crate::frame::shared_test_support::wiring;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, put_in_seat_map, take_from_seat_map};
use areka_sylphya::persist::withhold::WithholdGuard;
use areka_sylphya::store::MemBackend;
use areka_sylphya::{AskerId, ScopeRoots, SylphyaInit, SylphyaParts, WriteFailed, spawn_sylphya};
use log_capture_kit::{CapturedEvent, capture};
use std::path::{Path, PathBuf};
use wintf::ecs::world::tick_waker::testing;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).unwrap()
}

fn store() -> SylphyaParts {
    store_at("/g")
}

fn store_at(ghost_root: &str) -> SylphyaParts {
    spawn_sylphya(SylphyaInit::new(
        ScopeRoots {
            ghost: Some(PathBuf::from(ghost_root)),
            ..ScopeRoots::default()
        },
        MemBackend::new(),
    ))
}

fn kvs_of(parts: &SylphyaParts) -> Kvs {
    parts.reader.kvs(AskerId::new("ghost/a"))
}

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: name.to_owned(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn wired_seat(world: &mut World, name: &str) -> GhostSeatId {
    let id = seat(world, name);
    put_in_seat_map(world, id, wiring().1);
    id
}

fn notices(world: &World, seat: GhostSeatId) -> Vec<ScalingChange> {
    in_seat_map::<RuntimeWiring>(world, seat)
        .unwrap()
        .scaling_notices()
        .collect()
}

fn dropped(events: &[CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| {
            e.level == tracing::Level::DEBUG
                && e.field_str("event") == Some("scaling_notice_dropped")
        })
        .count()
}

fn notified_by(outcome: WriteOutcome) -> (WriteOutcome, Vec<ScalingChange>) {
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);
    let returned = notify_if_written(outcome, &sender, ScalingChange::Shell(zoom(150)));
    (returned, notices(&world, id))
}

#[test]
fn written_sends_the_value_once() {
    let (returned, got) = notified_by(WriteOutcome::Written);
    assert_eq!(returned, WriteOutcome::Written);
    assert_eq!(got, vec![ScalingChange::Shell(zoom(150))]);
}

#[test]
fn withheld_sends_nothing() {
    // The withhold registry is process-wide; a root of its own keeps parallel tests on "/g" writing.
    let parts = store_at("/g-withheld");
    let kvs = kvs_of(&parts);
    let _guard = WithholdGuard::under(Path::new("/g-withheld"));
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);

    let returned = write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(150)));

    assert_eq!(returned, WriteOutcome::Withheld);
    assert!(notices(&world, id).is_empty());
}

#[test]
fn failed_sends_nothing() {
    let parts = store();
    let kvs = kvs_of(&parts);
    parts.publisher.close();
    parts.handle.join().expect("join");
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);

    let returned = write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(150)));

    assert_eq!(returned, WriteOutcome::Failed(WriteFailed::Stopped));
    assert!(notices(&world, id).is_empty());
}

#[test]
fn refused_sends_nothing() {
    let (returned, got) = notified_by(WriteOutcome::Refused);
    assert_eq!(returned, WriteOutcome::Refused);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn written_value_lands_in_the_ghost_layer_and_reaches_the_seat() {
    let parts = store();
    let kvs = kvs_of(&parts);
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);

    let shell = write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(150)));
    let sync = write_scaling(&kvs, &sender, ScalingChange::BalloonSync(false));

    assert_eq!(
        (shell, sync),
        (WriteOutcome::Written, WriteOutcome::Written)
    );
    assert_eq!(
        kvs.get_in(PersistScope::Ghost, "areka.scaling.shell")
            .as_deref(),
        Some("150")
    );
    assert_eq!(
        kvs.get_in(PersistScope::Ghost, "areka.scaling.balloonsync")
            .as_deref(),
        Some("false")
    );
    assert_eq!(
        notices(&world, id),
        vec![
            ScalingChange::Shell(zoom(150)),
            ScalingChange::BalloonSync(false)
        ]
    );
}

#[test]
fn a_notice_wakes_the_next_frame() {
    let _lock = testing::lock();
    testing::clear();
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);

    notify_if_written(
        WriteOutcome::Written,
        &sender,
        ScalingChange::BalloonSync(true),
    );

    assert!(testing::woken());
}

#[test]
fn a_seat_whose_receiver_closed_keeps_the_outcome_and_logs_the_drop() {
    let parts = store();
    let kvs = kvs_of(&parts);
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);
    drop(take_from_seat_map::<RuntimeWiring>(&mut world, id));

    let (outcome, events) =
        capture(|| write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(200))));

    assert_eq!(outcome, WriteOutcome::Written);
    assert_eq!(dropped(&events), 1, "{events:?}");
    assert_eq!(
        kvs.get_in(PersistScope::Ghost, "areka.scaling.shell")
            .as_deref(),
        Some("200")
    );
}

#[test]
fn a_seat_without_wiring_still_writes_and_logs_the_drop() {
    let parts = store();
    let kvs = kvs_of(&parts);
    let mut world = World::new();
    let id = seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);

    let (outcome, events) =
        capture(|| write_scaling(&kvs, &sender, ScalingChange::BalloonSync(false)));

    assert_eq!(outcome, WriteOutcome::Written);
    assert_eq!(dropped(&events), 1, "{events:?}");
    assert_eq!(
        kvs.get_in(PersistScope::Ghost, "areka.scaling.balloonsync")
            .as_deref(),
        Some("false")
    );
}

#[test]
fn the_notice_arrives_after_the_requester_is_gone() {
    let parts = store();
    let mut world = World::new();
    let id = wired_seat(&mut world, "a");
    let sender = seat_scaling_sender(&world, id);
    let kvs = kvs_of(&parts);

    let requester =
        std::thread::spawn(move || write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(75))));
    let outcome = requester.join().unwrap();

    assert_eq!(outcome, WriteOutcome::Written);
    assert_eq!(notices(&world, id), vec![ScalingChange::Shell(zoom(75))]);
}

#[test]
fn a_notice_does_not_reach_another_seat() {
    let mut world = World::new();
    let first = wired_seat(&mut world, "a");
    let second = wired_seat(&mut world, "b");
    let sender = seat_scaling_sender(&world, first);

    notify_if_written(
        WriteOutcome::Written,
        &sender,
        ScalingChange::Shell(zoom(300)),
    );

    assert_eq!(
        notices(&world, first),
        vec![ScalingChange::Shell(zoom(300))]
    );
    assert!(notices(&world, second).is_empty());
}
