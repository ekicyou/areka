//! 標準の位置を解く拡大率と大きさの控えの決定論テスト。

use areka_emo_present::presenter::NativeExtent;
use bevy_ecs::prelude::*;
use wintf::ecs::{DPI, SizeI, WindowPos};

use super::{
    Face, LateExtent, face_without_hold, landed_face, layout_size, note_held_face,
    note_late_extent, note_settled_dpi, scope_waits, solve_with_balloon_size,
};
use crate::diag::PlacementRoute;
use crate::dpi_sync::DpiSyncHold;
use crate::follow::BalloonFollow;
use crate::reseed::test_support::{BALLOON, CHAR0, booted_world, new_shell};
use crate::reseed::{
    BalloonPlacementInputs, Layer, SideRule, SizeSource, StandardScope, install_balloon,
    resolve_scopes, resolve_standard_scopes,
};
use crate::resolver::{PointPx, SizePx};
use crate::spawn::GhostWindows;

fn no_balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: Default::default(),
    }
}

fn all_windows(windows: &GhostWindows) -> Vec<Entity> {
    windows
        .scopes()
        .flat_map(|s| [windows.char_window(s), windows.balloon_window(s)])
        .map(|w| w.expect("窓"))
        .collect()
}

fn set_dpi(world: &mut World, windows: &GhostWindows, dpi: u16) {
    for window in all_windows(windows) {
        world.entity_mut(window).insert(DPI::from_dpi(dpi, dpi));
    }
}

/// 100% を反映し終えた後に、窓の `DPI` だけが 150% へ変わった 2 スコープの窓。
fn dpi_ahead_of_layout() -> (World, GhostWindows) {
    let (mut world, windows) = booted_world(96);
    for window in all_windows(&windows) {
        note_settled_dpi(&mut world, window);
    }
    set_dpi(&mut world, &windows, 144);
    (world, windows)
}

/// 向きが右でずらし (30,40) のスコープ 0 と、左でずらし (-7,9) のスコープ 1 の標準。
fn standard(world: &World, windows: &GhostWindows) -> [StandardScope; 2] {
    resolve_standard_scopes(world, windows, &new_shell(&[]), &no_balloon())
        .try_into()
        .unwrap_or_else(|_| panic!("2 スコープとも解ける"))
}

#[test]
fn windows_without_notes_solve_with_their_dpi_and_size() {
    let (mut world, windows) = booted_world(96);
    set_dpi(&mut world, &windows, 144);

    let [s0, s1] = standard(&world, &windows);

    let base = s0.placement.balloon_offset_base;
    assert_eq!(base.dpi, Some(DPI::from_dpi(144, 144)));
    assert_eq!(
        base.offset,
        PointPx {
            x: CHAR0.w - 45,
            y: 60
        }
    );
    assert_eq!(
        s1.placement.balloon_offset,
        PointPx {
            x: -BALLOON.w - 11,
            y: 14
        }
    );
}

#[test]
fn standard_uses_the_settled_dpi_until_the_next_note() {
    let (mut world, windows) = dpi_ahead_of_layout();

    let [s0, _] = standard(&world, &windows);
    let base = s0.placement.balloon_offset_base;
    assert_eq!(base.dpi, Some(DPI::from_dpi(96, 96)));
    assert_eq!(
        base.offset,
        PointPx {
            x: CHAR0.w - 30,
            y: 40
        }
    );

    note_settled_dpi(&mut world, windows.char_window(0).unwrap());
    let [s0, _] = standard(&world, &windows);
    let base = s0.placement.balloon_offset_base;
    assert_eq!(base.dpi, Some(DPI::from_dpi(144, 144)));
    assert_eq!(
        base.offset,
        PointPx {
            x: CHAR0.w - 45,
            y: 60
        }
    );
}

#[test]
fn installed_follow_base_carries_the_settled_dpi() {
    let (mut world, windows) = dpi_ahead_of_layout();
    let [s0, _] = standard(&world, &windows);

    install_balloon(
        &mut world,
        &s0.running,
        &s0.placement,
        s0.settled,
        PlacementRoute::Restore,
    );

    let base = world
        .get::<BalloonFollow>(windows.char_window(0).unwrap())
        .unwrap()
        .base();
    assert_eq!(base.dpi, Some(DPI::from_dpi(96, 96)));
    assert_eq!(
        base.offset,
        PointPx {
            x: CHAR0.w - 30,
            y: 40
        }
    );
}

#[test]
fn standard_uses_the_noted_sizes_but_keeps_the_current_window_rect() {
    let (mut world, windows) = booted_world(96);
    let [before, _] = standard(&world, &windows);
    note_late_extent(
        &mut world,
        windows.char_window(0).unwrap(),
        Some(SizeI::new(651, 1030)),
    );
    note_late_extent(
        &mut world,
        windows.balloon_window(1).unwrap(),
        Some(SizeI::new(335, 237)),
    );

    let [s0, s1] = standard(&world, &windows);

    assert_eq!(s0.running.input.char_size, SizePx { w: 651, h: 1030 });
    assert_eq!(s0.placement.balloon_offset.x, 651 - 30);
    assert_eq!(s1.placement.balloon_offset.x, -335 - 7);
    assert_eq!(
        s0.running.char_rect, before.running.char_rect,
        "作業領域を選ぶ矩形は窓の今の矩形のまま"
    );
}

#[test]
fn balloon_size_given_by_the_caller_wins_over_the_note() {
    let (mut world, windows) = booted_world(96);
    note_late_extent(
        &mut world,
        windows.balloon_window(1).unwrap(),
        Some(SizeI::new(335, 237)),
    );

    let solved = resolve_scopes(
        &world,
        &windows,
        &new_shell(&[]),
        &no_balloon(),
        Layer::Script,
        SizeSource::Balloon(1, SizeI::new(500, 100)),
        SideRule::Keep,
    );

    assert_eq!(solved[1].placement.balloon_offset.x, -500 - 7);
}

#[test]
fn late_size_is_noted_only_while_it_differs_from_the_window() {
    let (mut world, windows) = booted_world(96);
    let window = windows.balloon_window(0).unwrap();
    let current = world.get::<WindowPos>(window).unwrap().size.unwrap();
    let coming = SizeI::new(335, 237);
    for settled in [Some(current), None] {
        note_late_extent(&mut world, window, Some(coming));
        assert_eq!(layout_size(&world, window), Some(coming));

        note_late_extent(&mut world, window, settled);
        assert!(!world.entity(window).contains::<LateExtent>());
        assert_eq!(layout_size(&world, window), Some(current));
    }
}

#[test]
fn scope_waits_on_a_hold_or_on_a_dpi_that_is_not_settled_yet() {
    type Pick = fn(&GhostWindows, usize) -> Option<Entity>;
    let picks: [Pick; 2] = [GhostWindows::char_window, GhostWindows::balloon_window];
    for pick in picks {
        let (mut world, windows) = booted_world(96);
        let window = pick(&windows, 0).unwrap();
        world.entity_mut(window).insert(DPI::from_dpi(144, 144));
        assert!(
            !scope_waits(&world, &windows, 0),
            "相を通っていない窓は待たない"
        );

        world
            .entity_mut(window)
            .insert(DpiSyncHold { since_frame: 1 });
        assert!(scope_waits(&world, &windows, 0), "札だけで待つ");
        assert!(
            !scope_waits(&world, &windows, 1),
            "ほかのスコープは待たない"
        );

        note_settled_dpi(&mut world, window);
        assert!(
            scope_waits(&world, &windows, 0),
            "拡大率が同じでも札があれば待つ"
        );

        world.entity_mut(window).remove::<DpiSyncHold>();
        assert!(!scope_waits(&world, &windows, 0));

        world.entity_mut(window).insert(DPI::from_dpi(192, 192));
        assert!(scope_waits(&world, &windows, 0), "拡大率の違いだけで待つ");
    }
}

fn native_of(face: Option<Face>) -> Option<NativeExtent> {
    face.map(|face| face.native)
}

#[test]
fn the_landed_face_follows_the_native_extent_only_when_a_size_is_noted() {
    let (mut world, windows) = booted_world(96);
    let balloon = windows.balloon_window(0).expect("窓");
    let (old, new) = (
        NativeExtent { w: 300, h: 200 },
        NativeExtent { w: 340, h: 240 },
    );
    assert_eq!(
        native_of(landed_face(&world, balloon)),
        None,
        "元の大きさの無い窓"
    );

    world.entity_mut(balloon).insert(old);
    assert_eq!(
        native_of(landed_face(&world, balloon)),
        Some(old),
        "控えの無い窓は今の面"
    );
    note_late_extent(&mut world, balloon, None);
    world.entity_mut(balloon).insert(new);
    assert_eq!(
        native_of(landed_face(&world, balloon)),
        Some(old),
        "絵が替わっただけ"
    );

    note_late_extent(&mut world, balloon, None);
    assert_eq!(
        native_of(landed_face(&world, balloon)),
        Some(new),
        "大きさが着いた"
    );

    world.entity_mut(balloon).remove::<NativeExtent>();
    note_late_extent(&mut world, balloon, None);
    assert_eq!(native_of(landed_face(&world, balloon)), None);
}

#[test]
fn the_face_a_held_window_passed_over_is_noted_apart_from_the_landed_face() {
    let (mut world, windows) = booted_world(96);
    let balloon = windows.balloon_window(0).expect("窓");
    let (old, new) = (
        NativeExtent { w: 300, h: 200 },
        NativeExtent { w: 340, h: 240 },
    );
    world.entity_mut(balloon).insert(old);
    note_late_extent(&mut world, balloon, None);
    assert_eq!(
        native_of(face_without_hold(&world, balloon)),
        Some(old),
        "見送った面が無い"
    );

    world.entity_mut(balloon).insert(new);
    assert_eq!(
        native_of(face_without_hold(&world, balloon)),
        Some(old),
        "絵が替わっただけ"
    );
    note_held_face(&mut world, balloon);
    assert_eq!(native_of(face_without_hold(&world, balloon)), Some(new));
    assert_eq!(
        native_of(landed_face(&world, balloon)),
        Some(old),
        "窓の大きさは前の面のまま"
    );

    world.entity_mut(balloon).insert(old);
    note_late_extent(&mut world, balloon, None);
    assert_eq!(
        native_of(face_without_hold(&world, balloon)),
        Some(old),
        "大きさが着くと、見送った面の控えは外れる"
    );

    world.entity_mut(balloon).insert(new);
    note_held_face(&mut world, balloon);
    world.entity_mut(balloon).remove::<NativeExtent>();
    note_held_face(&mut world, balloon);
    assert_eq!(
        native_of(face_without_hold(&world, balloon)),
        Some(old),
        "元の大きさの無い窓は控えない"
    );
}

#[test]
fn a_balloon_size_is_assumed_only_while_solving() {
    let (mut world, windows) = booted_world(96);
    let balloon = windows.balloon_window(0).expect("窓");
    let real = layout_size(&world, balloon).expect("大きさ");
    let assumed = SizeI::new(real.width + 60, real.height + 40);

    let mut seen = None;
    solve_with_balloon_size(&mut world, Some((assumed, balloon)), |world| {
        seen = layout_size(world, balloon);
    });
    assert_eq!(seen, Some(assumed));
    assert_eq!(
        layout_size(&world, balloon),
        Some(real),
        "解いた後は窓の大きさ"
    );

    solve_with_balloon_size(&mut world, None, |world| {
        seen = layout_size(world, balloon);
    });
    assert_eq!(seen, Some(real));
}
