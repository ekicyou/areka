//! アプリ全体の終わりの始まりを箱へ写す決定論テスト（偽の席・窓もゴーストも作らない）。

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use areka_input::{MouseWiring, RegionSource};
use areka_interface::exit::ExitOrigin;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, subscribe};
use areka_interface::seat_closing::SeatClosing;
use areka_kanade::{KanadeMsg, KanadeStopCause, KanadeStopped};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames, put_in_seat_map};
use areka_runtime::app_exit::quit_app;
use areka_runtime::hit_region::HitRegion;
use areka_sylphya::{PersistFailure, PersistFailureCause, PersistKey, PersistScope};
use log_capture_kit::{CapturedEvent, capture};
use wintf::AppExit;
use wintf::ecs::world::EcsWorld;
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::boot_guard::inbox::Offer;
use crate::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::exit_wait::{WorkGate, begin_close, register_gate};
use crate::seat_closing::{begin_app_ending, on_seat_stopped, request_close, request_close_all};
use crate::write_failure::fatal;

fn ask(n: u32) -> BootAsk {
    BootAsk {
        id: RequestId::new(n, Duration::ZERO),
        ghost: Some(GhostPoint::Name(format!("ghost-{n}"))),
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

/// kanade の代わりの受信端につないだ席。
fn seat(world: &mut World, name: &str) -> (GhostSeatId, mpsc::Receiver<KanadeMsg>) {
    let (seat, _) = GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.into(),
            sakura_name: name.into(),
        },
    );
    let (tx, rx) = mpsc::channel();
    put_in_seat_map(
        world,
        seat,
        MouseWiring::new(tx, RegionSource::Mock(no_hit)),
    );
    (seat, rx)
}

/// 頼みが 1 件届いている箱を World に置く。
fn door(world: &mut World) -> Arc<Inbox> {
    let inbox = Arc::new(Inbox::default());
    assert_eq!(inbox.offer(ask(1)), Offer::Queued);
    world.insert_resource(BootDoor(inbox.clone()));
    inbox
}

fn world_with_door() -> (World, Arc<Inbox>) {
    let mut world = World::new();
    crate::ghost_session::ghost_seats::install(&mut world);
    world.insert_non_send(AppExit::new());
    let inbox = door(&mut world);
    (world, inbox)
}

fn stopped(cause: KanadeStopCause) -> KanadeStopped {
    KanadeStopped {
        cause,
        handoff: None,
        closing_script: None,
    }
}

/// 箱が閉じていて、届いていた頼みを中身と理由つきの warn 1 件で捨てている。
#[track_caller]
fn assert_closed(inbox: &Inbox, events: &[CapturedEvent]) {
    assert!(inbox.is_closing(), "箱が閉じていない: {events:?}");
    assert!(inbox.take_all().is_empty(), "頼みが列に残っている");
    let dropped = events_named(events, "boot_request_dropped");
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(dropped[0].field_str("reason"), Some("closing"));
    assert!(
        dropped[0]
            .field("ask")
            .is_some_and(|ask| ask.contains("ghost-1")),
        "{events:?}"
    );
}

#[track_caller]
fn assert_open(inbox: &Inbox, events: &[CapturedEvent]) {
    assert!(!inbox.is_closing(), "箱が閉じている: {events:?}");
    assert!(events_named(events, "boot_request_dropped").is_empty());
}

#[test]
fn a_world_without_a_door_is_left_alone() {
    let mut world = World::new();
    let (_, events) = capture(|| {
        sync_door(&world);
        begin_app_ending(&mut world);
        sync_door(&world);
    });
    assert!(events_named(&events, "boot_request_dropped").is_empty());
    assert!(!world.contains_resource::<BootDoor>());
}

#[test]
fn the_door_stays_open_while_booting_without_seats() {
    let (world, inbox) = world_with_door();
    let (_, events) = capture(|| sync_door(&world));
    assert_open(&inbox, &events);
    assert_eq!(inbox.take_all(), [ask(1)]);
}

#[test]
fn accepting_the_close_of_the_last_seat_closes_the_door_before_returning() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    let (_, events) = capture(|| request_close(&mut world, a, 0));
    assert_closed(&inbox, &events);
}

#[test]
fn closing_one_of_two_seats_keeps_the_door_open_until_the_other_closes() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    let (b, _b_rx) = seat(&mut world, "b");

    let (_, events) = capture(|| request_close(&mut world, a, 0));
    assert_open(&inbox, &events);

    let (_, events) = capture(|| request_close(&mut world, b, 0));
    assert_closed(&inbox, &events);
}

#[test]
fn a_script_end_that_leaves_only_a_closing_seat_closes_the_door() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    let (b, _b_rx) = seat(&mut world, "b");
    request_close(&mut world, a, 0);
    assert!(!inbox.is_closing());

    let (_, events) = capture(|| on_seat_stopped(&mut world, b, stopped(KanadeStopCause::Quit)));
    assert_closed(&inbox, &events);
}

#[test]
fn a_script_end_that_leaves_an_open_seat_keeps_the_door_open() {
    let (mut world, inbox) = world_with_door();
    let (_a, _a_rx) = seat(&mut world, "a");
    let (b, _b_rx) = seat(&mut world, "b");

    let (_, events) = capture(|| on_seat_stopped(&mut world, b, stopped(KanadeStopCause::Quit)));
    assert_open(&inbox, &events);
}

#[test]
fn a_close_that_reaches_no_kanade_keeps_the_door_open() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    areka_placement::seat::take_from_seat_map::<MouseWiring>(&mut world, a);

    let (_, events) = capture(|| request_close(&mut world, a, 0));
    assert_open(&inbox, &events);
}

#[test]
fn close_all_closes_the_door_before_returning() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    let (_b, _b_rx) = seat(&mut world, "b");
    let (_, events) = capture(|| request_close_all(&mut world, a, 0));
    assert_closed(&inbox, &events);
}

#[test]
fn the_end_of_the_os_session_closes_the_door_before_returning() {
    let (mut world, inbox) = world_with_door();
    let (_a, _a_rx) = seat(&mut world, "a");
    let (_, events) = capture(|| begin_app_ending(&mut world));
    assert_closed(&inbox, &events);
}

#[test]
fn a_fatal_memory_write_closes_the_door_before_returning() {
    let (mut world, inbox) = world_with_door();
    let failure = PersistFailure {
        scope: PersistScope::App,
        dir: None,
        keys: vec![PersistKey::LastRunning],
        cause: PersistFailureCause::Io("denied".to_owned()),
    };
    let (_, events) = capture(|| fatal(&mut world, failure));
    assert_closed(&inbox, &events);
}

/// 上を通らない終わりは `begin_close` が、終了の始まりを知らせる前に閉じる。
#[test]
fn begin_close_after_quit_app_closes_the_door_before_telling_exit_started() {
    let _wakes = testing::lock();
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    areka_runtime::register_frame_system(world);
    let inbox = door(world);
    let notices = Mutex::new(subscribe(world));
    let (seen_tx, seen) = mpsc::channel();
    let seen_tx = Mutex::new(seen_tx);
    let watched = inbox.clone();
    world
        .resource_mut::<Schedules>()
        .add_systems(LayerNoticeDrain, move || {
            for notice in notices.lock().expect("受信端").try_iter() {
                assert!(matches!(notice, LayerNotice::ExitStarted), "{notice:?}");
                let _ = seen_tx.lock().expect("送信端").send(watched.is_closing());
            }
        });
    ecs.try_tick_world();
    let world = ecs.world_mut();
    register_gate(world, "test-work", Arc::new(WorkGate::default()));

    quit_app(world, ExitOrigin::Escape);
    assert!(!inbox.is_closing(), "`quit_app` だけでは閉じない");
    let (_, events) = capture(|| {
        let _ = begin_close(world);
    });

    assert_closed(&inbox, &events);
    assert_eq!(seen.try_iter().collect::<Vec<_>>(), [true]);
}

#[test]
fn the_door_reopens_only_when_an_open_seat_appears() {
    let (mut world, inbox) = world_with_door();
    let (a, _a_rx) = seat(&mut world, "a");
    request_close(&mut world, a, 0);
    assert!(inbox.is_closing());

    areka_placement::seat::forget_seat(&mut world, a);
    sync_door(&world);
    assert!(inbox.is_closing(), "最後の席を外した後は開かない");

    let (_b, _b_rx) = seat(&mut world, "b");
    assert!(!world.resource::<SeatClosing>().app_ending());
    sync_door(&world);
    assert!(!inbox.is_closing(), "終わらない席が増えれば受ける方へ戻る");
}
