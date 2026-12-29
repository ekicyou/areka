//! 席の窓の片付けのうち、areka-session の窓の開き方を使う試験。

use std::time::{Duration, Instant};

use areka_interface::exit::ExitOrigin;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::{GhostWindowMarker, spawn_ghost_windows};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::{BoxedCommand, WintfTaskPool};

use crate::ghost_session::{PreparedWindows, StartupDescriptValues, commit_ghost_windows};
use areka_runtime::app_exit::close_windows_for_restart;
use areka_runtime::app_exit::quit_app;
use bevy_ecs::prelude::*;
use wintf::AppExit;

/// スコープ 0 の配置（キャラ窓とバルーン窓を 1 枚ずつ生やす値）。
fn scope0_placement() -> areka_placement::resolver::ScopePlacement {
    use areka_placement::follow::OffsetBase;
    use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};

    ScopePlacement {
        scope: 0,
        char_pos: PointPx { x: 100, y: 100 },
        char_size: SizePx { w: 200, h: 300 },
        balloon_pos: PointPx { x: 320, y: 100 },
        balloon_size: SizePx { w: 180, h: 120 },
        balloon_offset: PointPx { x: 220, y: 0 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 220, y: 0 }),
        balloon_limit: false,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn open(world: &mut World, seat: GhostSeatId) {
    let titles = GhostTitles::from_scope_titles([(0, "scope-0".to_string())]);
    spawn_ghost_windows(world, seat, &[scope0_placement()], &titles);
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
