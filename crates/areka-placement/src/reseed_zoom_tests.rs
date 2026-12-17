//! 席の表示倍率での、バルーン位置初期化とシェルの差し替えの据え直しの決定論テスト。

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use bevy_ecs::prelude::*;
use wintf::ecs::DPI;

use super::BalloonPlacementInputs;
use super::apply_shell_descript;
use super::test_support::{CHAR0, booted_world, new_shell, position_of};
use crate::diag::PlacementRoute;
use crate::display_scaling::{DisplayScaling, StandardSizes};
use crate::face_windowposition::BalloonUserMoved;
use crate::follow::{BalloonFollow, OffsetBase, resize_window_to};
use crate::persist::balloon_offset_entries;
use crate::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{PointPx, SizePx};
use crate::script_balloon::{OffsetAxis, ScriptBalloonPlacement, ScriptOffset};
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::spawn::{BalloonKeywordBase, GhostWindows};

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の内の％")
}

fn no_balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: Default::default(),
    }
}

/// DPI 96・席の表示倍率 150% の、起動した 2 スコープの窓。
fn world_at_150() -> (World, GhostWindows) {
    let (mut world, windows) = booted_world(96);
    world.put_first_seat_state(DisplayScaling {
        shell: zoom(150),
        ..DisplayScaling::default()
    });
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

/// 100% で (−200, −40) にずらして覚え、150% で起動した形（基準は覚えた量と 100%、今のずれは 1.5 倍）。
fn shifted_at_full_zoom(
    world: &mut World,
    windows: &GhostWindows,
) -> Vec<(areka_sylphya::PersistKey, String)> {
    let saved = PointPx { x: -200, y: -40 };
    let c = windows.char_window(0).unwrap();
    let balloon = windows.balloon_window(0).unwrap();
    world.entity_mut(c).insert((
        BalloonFollow::placed(
            balloon,
            OffsetBase::unpinned(saved),
            PointPx { x: -300, y: -60 },
        ),
        BalloonUserMoved,
    ));
    balloon_offset_entries(0, saved)
}

#[test]
fn balloon_reset_places_the_balloon_on_the_standard_position_of_the_seat_zoom() {
    let (mut world, windows) = world_at_150();
    world.put_first_seat_state(DefaultPlacementBasis {
        source: new_shell(&[]),
        balloon: no_balloon(),
        shiori_kv: Default::default(),
    });
    let c = windows.char_window(0).unwrap();
    let b = windows.balloon_window(0).unwrap();
    let char_native = NativeExtent { w: 300, h: 460 };
    let balloon_native = NativeExtent { w: 150, h: 100 };
    world.entity_mut(c).insert(char_native);
    world.entity_mut(b).insert(balloon_native);

    assert!(reset_balloon_positions(
        &mut world,
        GhostSeatId::FIRST,
        BalloonResetTrigger::Menu
    ));

    // 新しいシェルの sakura のずらし (30,40) に 150% を掛けた標準の位置。
    let expected = PointPx {
        x: CHAR0.w - 45,
        y: 60,
    };
    let f = follow_of(&world, &windows, 0);
    assert_eq!(f.offset(), expected);
    assert_eq!(f.base().offset, expected);
    assert_eq!(f.base().dpi, Some(DPI::from_dpi(96, 96)));
    assert_eq!(f.base().zoom, zoom(150), "標準の基準に席の表示倍率を刻む");
    assert_eq!(relative_balloon(&world, &windows, 0), expected);
    assert_eq!(
        world.get::<StandardSizes>(c),
        Some(&StandardSizes {
            char: char_native,
            balloon: balloon_native,
        }),
        "初期化した位置の大きさを標準の位置の材料にする"
    );
}

#[test]
fn shell_switch_at_150_keeps_a_balloon_shifted_at_full_zoom_without_script_value() {
    let (mut world, windows) = world_at_150();
    let restored = shifted_at_full_zoom(&mut world, &windows);

    apply_shell_descript(
        &mut world,
        &windows,
        &new_shell(&[]),
        &no_balloon(),
        &restored,
    );

    let kept = PointPx { x: -300, y: -60 };
    let f = follow_of(&world, &windows, 0);
    assert_eq!(f.offset(), kept);
    assert_eq!(
        f.base(),
        OffsetBase::unpinned(PointPx { x: -200, y: -40 }),
        "基準は覚えた量と覚えた％のまま"
    );
    assert_eq!(relative_balloon(&world, &windows, 0), kept);
    assert!(
        world
            .entity(windows.char_window(0).unwrap())
            .contains::<BalloonUserMoved>()
    );
}

#[test]
fn shell_switch_at_150_keeps_a_balloon_shifted_at_full_zoom_with_script_value() {
    let (mut world, windows) = world_at_150();
    let restored = shifted_at_full_zoom(&mut world, &windows);
    let c = windows.char_window(0).unwrap();
    world.entity_mut(c).insert(ScriptBalloonPlacement {
        scope: 0,
        offset: Some(ScriptOffset {
            x: OffsetAxis::Absolute(100),
            y: OffsetAxis::Absolute(30),
        }),
        align: None,
    });

    apply_shell_descript(
        &mut world,
        &windows,
        &new_shell(&[]),
        &no_balloon(),
        &restored,
    );

    // 台本の分は今の描く倍率の px: (100 − 30, 30 − 40) × 1.5。新しいシェルの sakura は右なので x は向きが逆。
    let share = PointPx { x: -105, y: -15 };
    let kept = PointPx {
        x: -300 + share.x,
        y: -60 + share.y,
    };
    let f = follow_of(&world, &windows, 0);
    assert_eq!(f.offset(), kept);
    assert_eq!(
        f.base(),
        OffsetBase {
            offset: kept,
            dpi: Some(DPI::from_dpi(96, 96)),
            zoom: zoom(150),
        },
        "今のずれに足した値を、今の DPI と今の表示倍率の新しい基準にする"
    );
    assert_eq!(relative_balloon(&world, &windows, 0), kept);
    assert!(
        world.entity(c).contains::<BalloonUserMoved>(),
        "利用者が動かした印を付け直す"
    );
}

#[test]
fn keyword_rederive_writes_the_native_sizes_as_the_standard_material() {
    let (mut world, windows) = booted_world(96);
    let c = windows.char_window(0).unwrap();
    let b = windows.balloon_window(0).unwrap();
    assert!(
        world.entity(c).contains::<BalloonKeywordBase>(),
        "前提: 言葉で決めた位置"
    );
    let char_native = NativeExtent { w: 382, h: 547 };
    let balloon_native = NativeExtent { w: 223, h: 158 };
    world.entity_mut(c).insert(char_native);
    world.entity_mut(b).insert(balloon_native);

    resize_window_to(
        &mut world,
        c,
        SizePx { w: 382, h: 547 },
        PlacementRoute::ReportedSizeReconcile,
    );

    assert!(
        !world.entity(c).contains::<BalloonKeywordBase>(),
        "1 回の解き直しが済んだ"
    );
    assert_eq!(
        world.get::<StandardSizes>(c),
        Some(&StandardSizes {
            char: char_native,
            balloon: balloon_native,
        })
    );
}
