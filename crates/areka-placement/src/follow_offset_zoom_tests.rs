//! ずれの付け直しの比が「今の描く倍率 ÷ 基準の描く倍率」になる檻（表示倍率と合計の上限をまたぐ）。

use areka_emo_present::DisplayZoom;
use bevy_ecs::prelude::*;

use wintf::ecs::pointer::Phase;

use super::offset_space::{OffsetRescale, UnresolvedScale, rescale_follow_offset};
use super::test_support::{dpi, drag_event, fake_handle, window_pos_at};
use super::{BalloonFollow, OffsetBase, on_balloon_drag};
use crate::display_scaling::DisplayScaling;
use crate::resolver::PointPx;
use crate::seat::GhostSeatIndex;
use crate::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use crate::test_support::ensure_first_seat;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn pinned(x: i32, y: i32, d: u16, z: u16) -> OffsetBase {
    OffsetBase {
        offset: PointPx { x, y },
        dpi: Some(dpi(d)),
        zoom: zoom(z),
    }
}

fn rescaled(x: i32, y: i32) -> OffsetRescale {
    OffsetRescale::Rescaled {
        offset: PointPx { x, y },
        saturated: false,
    }
}

/// 本番の付け直しの系（`balloon_offset_follow.rs`）と同じ腕の書き方で 1 回観測する。
fn observe(follow: &mut BalloonFollow, d: u16, z: u16) -> PointPx {
    match rescale_follow_offset(&follow.base(), dpi(d), zoom(z)) {
        OffsetRescale::Anchored {
            base_dpi, offset, ..
        } => {
            follow.anchor_base_dpi(base_dpi);
            follow.apply_rescaled(offset);
        }
        OffsetRescale::Rescaled { offset, .. } => follow.apply_rescaled(offset),
        OffsetRescale::Unchanged => {
            let base = follow.base().offset;
            follow.apply_rescaled(base);
        }
        OffsetRescale::Unresolved { reason } => panic!("比を組めない: {reason:?}"),
    }
    follow.offset()
}

#[test]
fn same_zoom_below_the_cap_matches_the_dpi_ratio() {
    let offset = PointPx { x: -512, y: -48 };
    for z in [25u16, 50, 100, 150, 200] {
        for (d0, d1) in [(96u16, 144u16), (144, 96), (96, 120), (120, 192), (168, 96)] {
            assert!(
                !zoom(z).is_capped(u32::from(d0)) && !zoom(z).is_capped(u32::from(d1)),
                "前提: {z}% は {d0}・{d1} で上限に掛からない"
            );
            let dpi_only = rescale_follow_offset(
                &OffsetBase {
                    offset,
                    dpi: Some(dpi(d0)),
                    zoom: DisplayZoom::FULL,
                },
                dpi(d1),
                DisplayZoom::FULL,
            );
            assert_eq!(
                rescale_follow_offset(&pinned(offset.x, offset.y, d0, z), dpi(d1), zoom(z)),
                dpi_only,
                "{z}%: {d0} → {d1}"
            );
        }
        assert_eq!(
            rescale_follow_offset(&pinned(offset.x, offset.y, 144, z), dpi(144), zoom(z)),
            OffsetRescale::Unchanged,
            "{z}%: 同じ DPI は恒等"
        );
    }
    assert_eq!(
        rescale_follow_offset(&pinned(-512, -48, 144, 150), dpi(192), zoom(150)),
        rescaled(-683, -64)
    );
}

#[test]
fn moving_across_the_total_cap_follows_the_draw_scale_ratio() {
    // 400%: 96 では 4 倍、192 では表示倍率が 200% に下がって 4 倍のまま。
    assert_eq!(
        rescale_follow_offset(&pinned(-300, 30, 96, 400), dpi(192), zoom(400)),
        OffsetRescale::Unchanged
    );
    // 300%: 96 では 3 倍、192 では 200% × 2 = 4 倍。
    assert_eq!(
        rescale_follow_offset(&pinned(-300, 30, 96, 300), dpi(192), zoom(300)),
        rescaled(-400, 40)
    );
    assert_eq!(
        rescale_follow_offset(&pinned(-400, 40, 192, 300), dpi(96), zoom(300)),
        rescaled(-300, 30)
    );
    // 384 を超える画面では表示倍率が 1 まで下がる（480 で 5 倍）。
    assert_eq!(
        rescale_follow_offset(&pinned(-400, 40, 96, 400), dpi(480), zoom(400)),
        rescaled(-500, 50)
    );
    // 同じ DPI で表示倍率だけが変わる。
    assert_eq!(
        rescale_follow_offset(&pinned(-200, 30, 96, 100), dpi(96), zoom(150)),
        rescaled(-300, 45)
    );
}

#[test]
fn a_base_without_dpi_takes_the_current_dpi_and_only_the_zoom_difference() {
    let remembered = |x, y, z| OffsetBase::unpinned(PointPx { x, y }).with_zoom(zoom(z));
    assert_eq!(
        rescale_follow_offset(&remembered(-200, 30, 100), dpi(96), zoom(150)),
        OffsetRescale::Anchored {
            base_dpi: dpi(96),
            offset: PointPx { x: -300, y: 45 },
            saturated: false,
        }
    );
    // DPI の違いは直さない。192 では 400% が 200% に下がるので、100% との比は 2。
    assert_eq!(
        rescale_follow_offset(&remembered(-200, 30, 100), dpi(192), zoom(400)),
        OffsetRescale::Anchored {
            base_dpi: dpi(192),
            offset: PointPx { x: -400, y: 60 },
            saturated: false,
        }
    );
    assert_eq!(
        rescale_follow_offset(&remembered(-800, 7, 400), dpi(192), zoom(400)),
        OffsetRescale::Anchored {
            base_dpi: dpi(192),
            offset: PointPx { x: -800, y: 7 },
            saturated: false,
        }
    );
    assert_eq!(
        rescale_follow_offset(&remembered(-200, 30, 150), dpi(0), zoom(100)),
        OffsetRescale::Unresolved {
            reason: UnresolvedScale::ZeroCurrentDpi
        }
    );
}

#[test]
fn going_and_coming_back_returns_the_original_value() {
    let start = PointPx { x: -201, y: 37 };
    let mut follow =
        BalloonFollow::new(World::new().spawn_empty().id(), OffsetBase::unpinned(start));
    let path = [
        (96u16, 100u16),
        (144, 150),
        (192, 400),
        (480, 400),
        (96, 250),
        (144, 150),
        (96, 100),
        (96, 33),
        (192, 400),
        (96, 100),
    ];
    let mut first_seen: Vec<((u16, u16), PointPx)> = Vec::new();
    for (d, z) in path {
        let now = observe(&mut follow, d, z);
        match first_seen.iter().find(|(state, _)| *state == (d, z)) {
            Some((_, first)) => assert_eq!(now, *first, "{d} DPI・{z}% へ戻った"),
            None => first_seen.push(((d, z), now)),
        }
    }
    assert_eq!(follow.offset(), start);
    assert_eq!(
        follow.base(),
        OffsetBase {
            offset: start,
            dpi: Some(dpi(96)),
            zoom: DisplayZoom::FULL,
        }
    );
    assert_eq!(
        first_seen[1].1,
        PointPx { x: -452, y: 83 },
        "144 DPI・150% は 2.25 倍（空振りでないこと）"
    );
}

#[test]
fn placed_keeps_the_base_and_the_current_offset_apart() {
    let base = OffsetBase::unpinned(PointPx { x: -200, y: 0 }).with_zoom(zoom(100));
    let now = PointPx { x: -300, y: 0 };
    let follow = BalloonFollow::placed(World::new().spawn_empty().id(), base, now);
    assert_eq!(follow.base(), base);
    assert_eq!(follow.offset(), now);
}

#[test]
fn a_balloon_drag_stamps_the_seat_zoom_on_the_new_base() {
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);
    let seat_entity = world
        .resource::<GhostSeatIndex>()
        .entity(seat)
        .expect("席の entity");
    world
        .get_mut::<DisplayScaling>(seat_entity)
        .expect("席の表示倍率")
        .shell = zoom(150);
    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_at(1729, 401),
            GhostWindowMarker { seat },
            BalloonWindowMarker { scope: 0 },
        ))
        .id();
    let char_w = world
        .spawn((
            fake_handle(0x1000),
            window_pos_at(1207, 653),
            GhostWindowMarker { seat },
            CharWindowMarker { scope: 0 },
            BalloonFollow::new(balloon, OffsetBase::unpinned(PointPx { x: -412, y: -25 })),
        ))
        .id();
    world.entity_mut(char_w).insert(dpi(144));

    on_balloon_drag(
        &mut world,
        balloon,
        balloon,
        &Phase::Bubble(drag_event(balloon)),
    );

    assert_eq!(
        world.get::<BalloonFollow>(char_w).expect("追従").base(),
        OffsetBase {
            offset: PointPx { x: 522, y: -252 },
            dpi: Some(dpi(144)),
            zoom: zoom(150),
        }
    );
}
