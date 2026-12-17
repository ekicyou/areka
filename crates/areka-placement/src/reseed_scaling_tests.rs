//! 表示倍率の変わりで標準の位置を解き直す口の決定論テスト。

use std::collections::BTreeSet;

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use wintf::ecs::DPI;
use wintf::ecs::WindowDragging;

use super::{reseed_for_scaling, scaling_reseed_scopes, take_keyword_bases};
use crate::config::BalloonXMode;
use crate::diag::PlacementRoute;
use crate::display_scaling::{DisplayScaling, StandardSizes};
use crate::face_windowposition::BalloonUserMoved;
use crate::follow::{BalloonFollow, resize_window_to};
use crate::reseed::BalloonPlacementInputs;
use crate::reseed::test_support::{booted_world, new_shell, position_of};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{PointPx, SizePx, keyword_balloon_pos};
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::spawn::{BalloonKeywordBase, GhostWindows};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const CHAR_NATIVE: NativeExtent = NativeExtent { w: 300, h: 460 };
const BALLOON_NATIVE: NativeExtent = NativeExtent { w: 150, h: 100 };

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の内の％")
}

fn scopes(list: &[usize]) -> BTreeSet<usize> {
    list.iter().copied().collect()
}

fn no_balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: Default::default(),
    }
}

/// sakura のバルーンの `windowposition` の x が `center`（言葉で決めた位置）。
fn centered_balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: [(
            0,
            (
                WindowPosition::new(None, None),
                WindowPositionRaw::new(Some("center".to_string()), None),
            ),
        )]
        .into(),
    }
}

/// DPI 96 で起動した 2 スコープの窓を、席の表示倍率 150% にし、標準の位置の材料を据える。
///
/// 窓の今の大きさ（表示した面）は材料（採寸の面）× 1.5 と違う。窓の元の大きさも材料と違えておき、
/// 材料を書き換えたら分かるようにする。
fn world_at_150(balloon: BalloonPlacementInputs) -> (World, GhostWindows) {
    let (mut world, windows) = booted_world(96);
    world.put_first_seat_state(DisplayScaling {
        shell: zoom(150),
        ..DisplayScaling::default()
    });
    world.put_first_seat_state(DefaultPlacementBasis {
        source: new_shell(&[]),
        balloon,
        shiori_kv: Default::default(),
    });
    for scope in windows.scopes() {
        let c = windows.char_window(scope).unwrap();
        let b = windows.balloon_window(scope).unwrap();
        world.entity_mut(c).insert((
            StandardSizes {
                char: CHAR_NATIVE,
                balloon: BALLOON_NATIVE,
            },
            NativeExtent { w: 289, h: 458 },
        ));
        world.entity_mut(b).insert(NativeExtent { w: 149, h: 105 });
    }
    (world, windows)
}

fn follow_of(world: &World, windows: &GhostWindows, scope: usize) -> BalloonFollow {
    *world
        .get::<BalloonFollow>(windows.char_window(scope).unwrap())
        .unwrap()
}

fn relative_balloon(world: &World, windows: &GhostWindows, scope: usize) -> PointPx {
    let c = position_of(world, windows.char_window(scope).unwrap());
    let b = position_of(world, windows.balloon_window(scope).unwrap());
    PointPx {
        x: b.x - c.x,
        y: b.y - c.y,
    }
}

fn keyword_of(world: &World, windows: &GhostWindows, scope: usize) -> Option<BalloonKeywordBase> {
    world
        .get::<BalloonKeywordBase>(windows.char_window(scope).unwrap())
        .copied()
}

#[test]
fn a_shown_surface_of_another_size_resolves_the_same_relative_position_as_boot() {
    let (mut world, windows) = world_at_150(no_balloon());
    let other_before = follow_of(&world, &windows, 1);

    reseed_for_scaling(&mut world, SEAT, &scopes(&[0]), &scopes(&[]));

    // 採寸の面 300 × 1.5 = 450 の右に、sakura のずらし (30,40) × 1.5。窓の今の幅 434 は使わない。
    let expected = PointPx { x: 450 - 45, y: 60 };
    let f = follow_of(&world, &windows, 0);
    assert_eq!(f.offset(), expected);
    assert_eq!(f.base().offset, expected);
    assert_eq!(f.base().dpi, Some(DPI::from_dpi(96, 96)));
    assert_eq!(f.base().zoom, zoom(150));
    assert_eq!(relative_balloon(&world, &windows, 0), expected);
    assert_eq!(
        world.get::<StandardSizes>(windows.char_window(0).unwrap()),
        Some(&StandardSizes {
            char: CHAR_NATIVE,
            balloon: BALLOON_NATIVE,
        }),
        "材料は書き換えない"
    );
    assert_eq!(
        follow_of(&world, &windows, 1),
        other_before,
        "与えられていないスコープには触らない"
    );
}

#[test]
fn a_scope_without_standard_sizes_is_skipped_with_a_warning() {
    let (mut world, windows) = world_at_150(no_balloon());
    let c = windows.char_window(0).unwrap();
    world.entity_mut(c).remove::<StandardSizes>();
    let before = follow_of(&world, &windows, 0);

    let ((), events) =
        capture(|| reseed_for_scaling(&mut world, SEAT, &scopes(&[0]), &scopes(&[])));

    let skipped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("reseed_skipped"))
        .collect();
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].level, tracing::Level::WARN);
    assert_eq!(skipped[0].field("scope"), Some("0"));
    assert_eq!(skipped[0].field_str("reason"), Some("no_standard_sizes"));
    assert_eq!(follow_of(&world, &windows, 0), before);
}

#[test]
fn an_unused_keyword_position_keeps_its_one_time_rederive() {
    let (mut world, windows) = world_at_150(centered_balloon());
    assert!(
        keyword_of(&world, &windows, 0).is_some(),
        "前提: 起動の言葉で決めた位置"
    );

    let pending = take_keyword_bases(&mut world, SEAT, &scopes(&[0, 1]));
    assert_eq!(pending, scopes(&[0]));
    assert_eq!(keyword_of(&world, &windows, 0), None, "一時に外す");

    reseed_for_scaling(&mut world, SEAT, &scopes(&[0, 1]), &pending);

    let keyword = keyword_of(&world, &windows, 0).expect("まだ使われていなかったので戻す");
    assert_eq!(keyword.mode, BalloonXMode::CenterTop);
    assert_eq!(keyword_of(&world, &windows, 1), None);
    // 採寸の面 (300,460)・(150,100) × 1.5 の中央の上。
    let standard = keyword_balloon_pos(
        keyword.mode,
        PointPx { x: 0, y: 0 },
        SizePx { w: 450, h: 690 },
        SizePx { w: 225, h: 150 },
        keyword.adjust,
    )
    .unwrap();
    assert_eq!(follow_of(&world, &windows, 0).offset(), standard);

    let c = windows.char_window(0).unwrap();
    resize_window_to(
        &mut world,
        c,
        SizePx { w: 433, h: 687 },
        PlacementRoute::ReportedSizeReconcile,
    );
    assert_eq!(
        keyword_of(&world, &windows, 0),
        None,
        "1 回の解き直しが走った"
    );
    assert_ne!(follow_of(&world, &windows, 0).offset(), standard);
}

#[test]
fn a_used_keyword_position_is_not_given_back() {
    let (mut world, windows) = world_at_150(centered_balloon());
    world
        .entity_mut(windows.char_window(0).unwrap())
        .remove::<BalloonKeywordBase>();

    let pending = take_keyword_bases(&mut world, SEAT, &scopes(&[0, 1]));
    reseed_for_scaling(&mut world, SEAT, &scopes(&[0, 1]), &pending);

    assert!(pending.is_empty());
    assert_eq!(keyword_of(&world, &windows, 0), None);
}

#[test]
fn scopes_the_user_moved_or_is_dragging_are_not_resolved_again() {
    let (mut world, windows) = booted_world(96);
    let all = scopes(&[0, 1]);
    assert_eq!(scaling_reseed_scopes(&world, SEAT, &all), all);

    world
        .entity_mut(windows.char_window(0).unwrap())
        .insert(BalloonUserMoved);
    assert_eq!(scaling_reseed_scopes(&world, SEAT, &all), scopes(&[1]));

    world
        .entity_mut(windows.balloon_window(1).unwrap())
        .insert(WindowDragging);
    assert_eq!(scaling_reseed_scopes(&world, SEAT, &all), scopes(&[]));
}
