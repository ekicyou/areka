//! OS のセッションの終了の受け手が組む順・予算と、受け手を差す窓のテスト。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use areka_interface::layer_notice::{
    LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe, tell,
};
use areka_kanade::{KanadeMsg, KanadeNotice, KanadeStopCause, KanadeStopped};
use areka_placement::seat::GhostSeatId;
use areka_session::exit_wait::{WorkGate, register_gate};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::register_systems;
use bevy_ecs::prelude::{IntoScheduleConfigs, On, Remove};
use log_capture_kit::capture;
use wintf::AppExit;

use super::*;
use crate::body_register::register_body;
use crate::session_tests::events_named;

/// 本番と同じ登録の World。ゴーストの窓が閉じるたびに知らせを 1 件送り、受け手は受けたことを記録に残す。
fn world_telling_on_window_close() -> World {
    struct Inbox(Receiver<LayerNotice>);

    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, crate::BODY_SYSTEMS);
    register_body(&mut world);
    let inbox = subscribe(&mut world);
    world.insert_non_send(Inbox(inbox));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        (|world: &mut World| {
            for notice in world.non_send::<Inbox>().0.try_iter() {
                if matches!(notice, LayerNotice::SeatWindowsChanged { .. }) {
                    tracing::info!(event = "told");
                }
            }
        })
        .in_set(LayerNoticeOrder::Body),
    );
    world.add_observer(|_: On<Remove<GhostWindowMarker>>, mut commands: Commands| {
        commands.queue(|world: &mut World| {
            tell(
                world,
                LayerNotice::SeatWindowsChanged {
                    seat: GhostSeatId::FIRST,
                },
            );
        });
    });
    world
}

fn seat(world: &mut World) -> (Receiver<KanadeMsg>, mpsc::Sender<KanadeNotice>) {
    let (kanade, requests) = mpsc::channel();
    let (notify, notices) = mpsc::channel();
    add_seat_for_test(
        world,
        SeatFixture {
            name: "Alpha".to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/Alpha"),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    (requests, notify)
}

/// 書いている最中の背景の仕事 1 本を据えて `budget` で受け手を通し、土台を止める関数が受けた予算と、記録の名前の並びを返す。
fn end_with_writing_work(world: &mut World, budget: WaitBudget) -> (Vec<WaitBudget>, Vec<String>) {
    let gate = Arc::new(WorkGate::default());
    register_gate(world, "test-work", gate.clone(), |_| {});
    assert!(gate.enter_write());
    let stops = Mutex::new(Vec::new());

    let ((), events) = capture(|| {
        end_session(world, budget, |_, budget| {
            stops.lock().unwrap().push(budget);
            tracing::info!(event = "fake_stop_reactor");
        });
    });
    let names = events
        .iter()
        .filter_map(|e| e.field_str("event").map(str::to_owned))
        .collect();
    (stops.into_inner().unwrap(), names)
}

fn only(names: &[String], wanted: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|n| wanted.contains(&n.as_str()))
        .cloned()
        .collect()
}

/// 後始末（窓を閉じる → 背景の書き込みの待ち）→ その間に送った知らせの取り出し → 土台の停止 → 終わりの記録の順に、同じ予算で走る。
#[test]
fn session_end_stops_reactor_once_after_background_wait_with_same_budget() {
    let mut world = world_telling_on_window_close();
    let _seat = seat(&mut world);
    let budget = WaitBudget {
        started: Instant::now(),
        limit: Duration::from_millis(200),
    };

    let (stops, names) = end_with_writing_work(&mut world, budget);

    assert_eq!(
        stops
            .iter()
            .map(|b| (b.started, b.limit))
            .collect::<Vec<_>>(),
        [(budget.started, budget.limit)]
    );
    let mut order = only(
        &names,
        &[
            "os_session_end_begin",
            "app_exit",
            "exit_wait_timeout",
            "told",
            "fake_stop_reactor",
            "os_session_end_done",
        ],
    );
    order.dedup();
    assert_eq!(
        order,
        [
            "os_session_end_begin",
            "app_exit",
            "exit_wait_timeout",
            "told",
            "fake_stop_reactor",
            "os_session_end_done",
        ],
        "{names:?}"
    );
}

/// 予算を使い切った後でも土台は止め、同じ予算を渡す（待つ残りは 0・後始末の全体が上限を越えない）。
#[test]
fn session_end_stops_reactor_even_after_budget_is_spent() {
    let mut world = world_telling_on_window_close();
    let _seat = seat(&mut world);
    let limit = Duration::from_secs(3);
    let budget = WaitBudget {
        started: Instant::now() - limit,
        limit,
    };

    let (stops, _) = end_with_writing_work(&mut world, budget);

    assert_eq!(
        stops
            .iter()
            .map(|b| (
                b.started,
                b.limit,
                b.limit.saturating_sub(b.started.elapsed())
            ))
            .collect::<Vec<_>>(),
        [(budget.started, limit, Duration::ZERO)]
    );
}

/// 終わる相で止まりを捌いて送った知らせは、終了を指示する段より前に受け手へ渡る。
#[test]
fn a_notice_from_the_ending_phase_is_drained_before_the_exit_order() {
    let mut world = world_telling_on_window_close();
    let (_requests, notify) = seat(&mut world);
    notify
        .send(KanadeNotice::Stopped(KanadeStopped {
            cause: KanadeStopCause::Quit,
            handoff: None,
            closing_script: None,
        }))
        .expect("停止通知を積める");

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));

    let names: Vec<_> = events
        .iter()
        .filter_map(|e| e.field_str("event").map(str::to_owned))
        .collect();
    let mut order = only(&names, &["app_exit", "told", "app_exit_again"]);
    order.dedup();
    assert_eq!(
        order,
        ["app_exit", "told", "app_exit_again", "app_exit"],
        "{names:?}"
    );
}

fn session_end_of(world: &World, window: Entity) -> Option<fn(&mut World, Entity)> {
    world.get::<OnSessionEnd>(window).map(|c| c.0)
}

fn is_the_body_receiver(world: &World, window: Entity) -> bool {
    session_end_of(world, window)
        .is_some_and(|f| std::ptr::fn_addr_eq(f, on_os_session_end as fn(&mut World, Entity)))
}

fn body_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_body(&mut world);
    world
}

fn ghost_marker() -> GhostWindowMarker {
    GhostWindowMarker {
        seat: GhostSeatId::FIRST,
    }
}

fn handle() -> WindowHandle {
    WindowHandle::from_raw(0x5e55 as *mut _)
}

/// 本番の登録では、HWND が付いたゴーストの窓が、起動の後で増えた窓も含めて、付いたフレームの末尾で受け手を持つ。印の無い窓は持たない。
#[test]
fn every_ghost_window_gets_the_receiver_in_the_frame_its_handle_appears() {
    let mut world = body_world();
    let first = world.spawn((ghost_marker(), handle())).id();
    let waiting = world.spawn(ghost_marker()).id();
    let plain = world.spawn(handle()).id();
    let got = |world: &World, windows: &[Entity]| -> Vec<bool> {
        windows
            .iter()
            .map(|&w| is_the_body_receiver(world, w))
            .collect()
    };

    world.run_schedule(FrameFinalize);
    assert_eq!(got(&world, &[first, waiting, plain]), [true, false, false]);

    world.entity_mut(waiting).insert(handle());
    let added = world.spawn((ghost_marker(), handle())).id();
    world.run_schedule(FrameFinalize);
    assert_eq!(got(&world, &[waiting, added]), [true, true]);
    assert!(session_end_of(&world, plain).is_none());
}

/// ゴーストの窓とタスクバーの窓は同じ受け手を持ち、両方に届いても後始末は 1 回だけ走る。
#[test]
fn os_session_end_on_the_taskbar_window_and_a_ghost_window_cleans_up_once() {
    let mut world = body_world();
    let ghost = world.spawn((ghost_marker(), handle())).id();
    world.run_schedule(FrameFinalize);
    crate::taskbar_button::install(&mut world);
    let bar = world
        .query_filtered::<Entity, With<crate::taskbar_button::TaskbarButtonWindow>>()
        .single(&world)
        .expect("タスクバー用の窓は 1 つ");
    assert!(is_the_body_receiver(&world, ghost));
    assert!(is_the_body_receiver(&world, bar));
    let receivers = [bar, ghost].map(|w| (w, session_end_of(&world, w).expect("受け手が在る")));

    let ((), events) = capture(|| {
        for (window, receive) in receivers {
            receive(&mut world, window);
        }
    });

    assert_eq!(
        [
            "os_session_end_begin",
            "os_session_end_done",
            "os_session_end_again"
        ]
        .map(|name| events_named(&events, name).len()),
        [1, 1, 1],
        "{events:?}"
    );
}
