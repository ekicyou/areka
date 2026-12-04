// `\![move]` の基準の他のゴーストの解きと、2 体の World で指令の席の窓だけが他の席の窓を基準に動くことの試験。

use areka_emo_compose::ScaleRatio;
use areka_placement::resolver::{Anchor, PointPx, SizePx};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::{GhostWindows, spawn_ghost_windows};
use areka_placement::test_support::fake_handle;
use bevy_ecs::world::World;
use log_capture_kit::capture;

use super::*;
use crate::move_cue::apply_move_tests::{events_named, placement, pos_of};
use crate::move_cue::{AxisSpec, MoveDirective, RefPoint, apply_move_directive};

fn seat(world: &mut World, sakura_name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: format!("{sakura_name}-ghost"),
        sakura_name: sakura_name.to_string(),
    };
    GhostSeatIndex::allocate(world, names).0
}

#[test]
fn first_running_seat_with_the_sakura_name_wins() {
    let mut world = World::new();
    let _a = seat(&mut world, "あ");
    let b = seat(&mut world, "べ");
    let _b2 = seat(&mut world, "べ");
    assert_eq!(
        resolve_other_ghost_base(&world, "べ", 1),
        OtherGhostBase::Seat { seat: b, scope: 1 }
    );
}

#[test]
fn own_sakura_name_resolves_to_own_seat_and_scope() {
    let mut world = World::new();
    let a = seat(&mut world, "あ");
    let _b = seat(&mut world, "べ");
    assert_eq!(
        resolve_other_ghost_base(&world, "あ", 1),
        OtherGhostBase::Seat { seat: a, scope: 1 }
    );
}

#[test]
fn unknown_or_empty_sakura_name_is_not_running() {
    let mut world = World::new();
    assert_eq!(
        resolve_other_ghost_base(&world, "あ", 0),
        OtherGhostBase::NotRunning
    );
    let _a = seat(&mut world, "あ");
    let _blank = seat(&mut world, "");
    for name in ["い", ""] {
        assert_eq!(
            resolve_other_ghost_base(&world, name, 0),
            OtherGhostBase::NotRunning,
            "{name:?}"
        );
    }
}

/// A の scope0・scope1 の窓（左上・大きさ）。
const A0: (PointPx, SizePx) = (PointPx { x: 1000, y: 300 }, SizePx { w: 400, h: 600 });
const A1: (PointPx, SizePx) = (PointPx { x: 200, y: 500 }, SizePx { w: 300, h: 400 });
/// B の scope0・scope1 の窓。
const B0: (PointPx, SizePx) = (PointPx { x: 1500, y: 100 }, SizePx { w: 350, h: 500 });
const B1: (PointPx, SizePx) = (PointPx { x: 600, y: 200 }, SizePx { w: 250, h: 300 });

fn windows_for(
    world: &mut World,
    seat: GhostSeatId,
    s: [(PointPx, SizePx); 2],
    raw: usize,
) -> GhostWindows {
    let gw = spawn_ghost_windows(
        world,
        seat,
        &[
            placement(0, s[0].0, s[0].1, Anchor::Free, false),
            placement(1, s[1].0, s[1].1, Anchor::Free, false),
        ],
        &GhostTitles::from_scope_titles([(0, "0".to_string()), (1, "1".to_string())]),
    );
    for (i, scope) in [0, 1].into_iter().enumerate() {
        for (j, e) in [gw.char_window(scope), gw.balloon_window(scope)]
            .into_iter()
            .enumerate()
        {
            world
                .entity_mut(e.unwrap())
                .insert(fake_handle(raw + i * 2 + j));
        }
    }
    gw
}

fn two_seats() -> (World, (GhostSeatId, GhostWindows), GhostWindows) {
    let mut world = World::new();
    let a = seat(&mut world, "あ");
    let b = seat(&mut world, "べ");
    let gwa = windows_for(&mut world, a, [A0, A1], 0x100);
    let gwb = windows_for(&mut world, b, [B0, B1], 0x200);
    (world, (a, gwa), gwb)
}

fn move_scope0(base: MoveBase) -> MoveDirective {
    MoveDirective {
        scope: 0,
        x: AxisSpec::Px(10),
        y: AxisSpec::Px(20),
        duration_ms: 0,
        base,
        base_offset: RefPoint::LEFT_TOP,
        move_offset: RefPoint::LEFT_TOP,
        ignore_sticky_window: false,
    }
}

fn positions(world: &World, gw: &GhostWindows) -> Vec<(i32, i32)> {
    [0, 1]
        .into_iter()
        .flat_map(|s| [gw.char_window(s), gw.balloon_window(s)])
        .map(|e| {
            let p = pos_of(world, e.unwrap());
            (p.x, p.y)
        })
        .collect()
}

#[test]
fn a_moves_only_its_own_window_against_b_scope1() {
    let (mut world, (a, gwa), gwb) = two_seats();
    let b_before = positions(&world, &gwb);
    let a1_before = pos_of(&world, gwa.char_window(1).unwrap());

    let base = MoveBase::OtherGhost {
        sakura_name: "べ".to_string(),
        scope: 1,
    };
    assert!(apply_move_directive(
        &mut world,
        a,
        &move_scope0(base),
        ScaleRatio::ONE
    ));

    let a0 = pos_of(&world, gwa.char_window(0).unwrap());
    assert_eq!((a0.x, a0.y), (B1.0.x + 10, B1.0.y + 20));
    assert_eq!(pos_of(&world, gwa.char_window(1).unwrap()), a1_before);
    assert_eq!(positions(&world, &gwb), b_before);
}

#[test]
fn not_running_base_falls_back_to_own_scope0_and_records_it() {
    let (mut world, (a, gwa), gwb) = two_seats();
    let b_before = positions(&world, &gwb);
    let mut directive = move_scope0(MoveBase::OtherGhost {
        sakura_name: "い".to_string(),
        scope: 1,
    });
    directive.scope = 1;

    let (moved, events) =
        capture(|| apply_move_directive(&mut world, a, &directive, ScaleRatio::ONE));
    assert!(moved);
    let a1 = pos_of(&world, gwa.char_window(1).unwrap());
    assert_eq!((a1.x, a1.y), (A0.0.x + 10, A0.0.y + 20));
    assert_eq!(positions(&world, &gwb), b_before);
    let substituted = events_named(&events, "move_arg_substituted");
    assert_eq!(substituted.len(), 1, "{events:?}");
}

#[test]
fn b_scope_without_window_moves_against_the_screen() {
    let (mut world, (a, _gwa), gwb) = two_seats();
    let base = MoveBase::OtherGhost {
        sakura_name: "べ".to_string(),
        scope: 5,
    };
    let b_before = positions(&world, &gwb);
    let (_, events) =
        capture(|| apply_move_directive(&mut world, a, &move_scope0(base), ScaleRatio::ONE));
    let frames = events_named(&events, "move_frame_substituted");
    assert_eq!(frames.len(), 1, "{events:?}");
    assert_eq!(positions(&world, &gwb), b_before);
}
