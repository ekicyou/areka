//! 2 つの席の片方だけを閉じる試験。

use std::time::{Duration, Instant};

use areka_placement::chain_finalize::ChainFinalized;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_placement::seat_windows::{put_seat_state, seat_state, seat_windows, seat_windows_epoch};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::spawn_ghost_windows;
use areka_placement::sticky_group_ledger::{StickyGroupLedger, seed_sticky_descript};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::{BoxedCommand, WintfTaskPool};

use super::*;
use crate::ghost_session::{PreparedWindows, StartupDescriptValues, commit_ghost_windows};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn open(world: &mut World, seat: GhostSeatId) {
    let titles = GhostTitles::from_scope_titles([(0, "scope-0".to_string())]);
    spawn_ghost_windows(world, seat, &[super::tests::scope0_placement()], &titles);
}

fn open_with_ledgers(world: &mut World, seat: GhostSeatId) {
    open(world, seat);
    seed_sticky_descript(world, seat, Some("0,1"));
    put_seat_state(world, seat, ChainFinalized);
}

fn window_entities(world: &mut World, seat: GhostSeatId) -> Vec<Entity> {
    let mut windows: Vec<Entity> = world
        .query::<(Entity, &GhostWindowMarker)>()
        .iter(world)
        .filter(|(_, marker)| marker.seat == seat)
        .map(|(entity, _)| entity)
        .collect();
    windows.sort();
    windows
}

#[derive(Debug, PartialEq)]
struct SeatSnapshot {
    windows: Vec<Entity>,
    registry: Option<Vec<(usize, Option<Entity>, Option<Entity>)>>,
    sticky_ledger: bool,
    finalized: bool,
    epoch: Option<u64>,
}

fn snapshot(world: &mut World, seat: GhostSeatId) -> SeatSnapshot {
    let windows = window_entities(world, seat);
    SeatSnapshot {
        windows,
        registry: seat_windows(world, seat).map(|gw| {
            gw.scopes()
                .map(|scope| (scope, gw.char_window(scope), gw.balloon_window(scope)))
                .collect()
        }),
        sticky_ledger: seat_state::<StickyGroupLedger>(world, seat).is_some(),
        finalized: seat_state::<ChainFinalized>(world, seat).is_some(),
        epoch: seat_windows_epoch(world, seat),
    }
}

#[test]
fn closing_one_of_two_seats_leaves_the_other_seats_windows_ledgers_and_epoch() {
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    open_with_ledgers(&mut world, a);
    open_with_ledgers(&mut world, b);
    let a_before = snapshot(&mut world, a);
    let b_before = snapshot(&mut world, b);

    let closed = close_windows_for_restart(&mut world, a);

    assert_eq!(
        (
            (closed.seat, closed.closed()),
            snapshot(&mut world, a),
            snapshot(&mut world, b),
            a_before.windows.len(),
        ),
        (
            (a, 2),
            SeatSnapshot {
                windows: Vec::new(),
                registry: None,
                sticky_ledger: false,
                finalized: false,
                epoch: Some(1),
            },
            b_before,
            2,
        ),
        "(閉じた席と枚数, 閉じた席, 残した席, 閉じる前の窓の数)"
    );
}

fn fake_prepared(world_seat_marker: fn(&mut World, GhostSeatId)) -> PreparedWindows {
    PreparedWindows {
        descript: StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: areka_placement::AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        },
        ghost_root: std::path::PathBuf::from("ghost-root"),
        raise_on_talk: true,
        spawn: Box::new(move |world: &mut World, seat| world_seat_marker(world, seat)),
    }
}

fn drain_two(world: &World) -> Vec<BoxedCommand> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pending = Vec::new();
    while pending.len() < 2 && Instant::now() < deadline {
        pending.extend(world.resource::<WintfTaskPool>().drain_commands());
        std::thread::yield_now();
    }
    pending
}

#[test]
fn a_closure_posted_before_its_seat_closed_makes_no_windows_and_the_other_seats_still_does() {
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    world.insert_resource(WintfTaskPool::with_threads(1));
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    commit_ghost_windows(&mut world, fake_prepared(open), a);
    commit_ghost_windows(&mut world, fake_prepared(open), b);
    let _closed = close_windows_for_restart(&mut world, a);
    let pending = drain_two(&world);
    let queued = pending.len();

    let ((), events) = capture(|| {
        for command in pending {
            command(&mut world);
        }
    });

    let stale_seats: Vec<Option<String>> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_windows_stale"))
        .map(|e| e.field("seat").map(str::to_owned))
        .collect();
    assert_eq!(
        (
            queued,
            window_entities(&mut world, a).len(),
            window_entities(&mut world, b).len(),
            stale_seats,
        ),
        (2, 0, 2, vec![Some(a.to_string())]),
        "(着いた閉包, 閉じた席の窓, 残した席の窓, 古い閉包の記録の席): {events:?}"
    );
}

#[test]
fn quitting_closes_every_seats_windows_and_advances_every_seats_epoch() {
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    open(&mut world, a);
    open(&mut world, b);

    let closed = quit_app(&mut world, ExitOrigin::Smoke);

    assert_eq!(
        (
            closed,
            window_entities(&mut world, a).len() + window_entities(&mut world, b).len(),
            seat_windows_epoch(&world, a),
            seat_windows_epoch(&world, b),
        ),
        (4, 0, Some(1), Some(1)),
        "(閉じた枚数, 残った窓, A の閉じた回数, B の閉じた回数)"
    );
}

#[test]
fn closing_a_seat_drops_the_drag_only_when_the_drag_is_in_that_seat() {
    use areka_placement::follow::{CharDragSession, begin_char_drag};

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    open(&mut world, a);
    open(&mut world, b);
    let dragged = seat_windows(&world, b)
        .and_then(|gw| gw.char_window(0))
        .expect("席 B の scope 0 のキャラ窓");
    begin_char_drag(&mut world, dragged);

    let _closed = close_windows_for_restart(&mut world, a);
    let after_other_seat = world
        .get_resource::<CharDragSession>()
        .map(CharDragSession::seat);
    let _closed = close_windows_for_restart(&mut world, b);

    assert_eq!(
        (
            after_other_seat,
            world.contains_resource::<CharDragSession>()
        ),
        (Some(Some(b)), false),
        "(席 A を閉じた後のドラッグの席, 席 B を閉じた後にドラッグが残る)"
    );
}

fn publish_seat_chain(world: &mut World, seat: GhostSeatId) {
    let members = window_entities(world, seat);
    let plan = wintf::ecs::window::ChainPlan {
        members,
        ..Default::default()
    };
    areka_placement::zorder_chain_compose::publish_chain_plan(world, seat, Some(plan));
}

fn chain_keys(world: &World) -> Option<Vec<wintf::ecs::window::ZOrderChainKey>> {
    world
        .get_resource::<ZOrderChainPlan>()
        .map(|plan| plan.chains.keys().copied().collect())
}

#[test]
fn closing_a_seat_drops_only_that_seats_chain_and_quitting_drops_the_receiver() {
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    open(&mut world, a);
    open(&mut world, b);
    publish_seat_chain(&mut world, a);
    publish_seat_chain(&mut world, b);
    let b_chain = |world: &World| {
        world
            .get_resource::<ZOrderChainPlan>()
            .and_then(|plan| plan.chains.get(&b.chain_key()))
            .map(|entry| entry.plan.clone())
    };
    let b_before = b_chain(&world);

    let _closed = close_windows_for_restart(&mut world, a);
    let after_close = (chain_keys(&world), b_chain(&world) == b_before);
    let _ = quit_app(&mut world, ExitOrigin::Smoke);

    assert_eq!(
        (after_close, chain_keys(&world)),
        ((Some(vec![b.chain_key()]), true), None),
        "((席 A を閉じた後の鍵, B の鎖が同じ), 終了の後の鍵)"
    );
}

/// 席の窓の片付け（切り替え・降ろす・終了）は、スコープ 2 以降の窓も同じ席の窓として閉じる。
#[test]
fn closing_and_quitting_take_down_the_extra_scope_windows_too() {
    use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    spawn_seat_windows_for_test(&mut world, a, &[0, 1, 2, 3], "a");
    spawn_seat_windows_for_test(&mut world, b, &[0, 1, 2], "b");

    let closed = close_windows_for_restart(&mut world, a);
    let after_close = (
        closed.closed(),
        window_entities(&mut world, a).len(),
        window_entities(&mut world, b).len(),
    );
    let quit = quit_app(&mut world, ExitOrigin::Smoke);

    assert_eq!(
        (after_close, quit, window_entities(&mut world, b).len()),
        ((8, 0, 6), 6, 0),
        "((閉じた A の枚数, A の残り, B の残り), 終了で閉じた枚数, B の残り)"
    );
}
