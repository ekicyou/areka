use super::super::*;
use super::make_global_arrangement;
use crate::ecs::types::{Point, SizeI};
use bevy_ecs::world::World;

// ========================================================================
// hit_test_ex テスト
// ========================================================================

/// hit_test_ex: ツリー走査で最前面エンティティとリージョン名を返す
#[test]
fn test_hit_test_ex_returns_region_name() {
    let mut world = World::new();

    let region_map = HitRegionMap::builder()
        .rect("head", 0.0, 0.0, 100.0, 50.0)
        .rect("body", 0.0, 50.0, 100.0, 50.0)
        .build()
        .unwrap();

    let entity = world
        .spawn((
            make_global_arrangement(0.0, 0.0, 100.0, 100.0),
            HitTest::named_regions(),
            region_map,
        ))
        .id();

    let root = world.spawn_empty().id();
    world.entity_mut(root).add_children(&[entity]);

    let result = hit_test_ex(&world, root, PointF::new(50.0, 25.0));
    assert!(result.is_some());
    let result = result.unwrap();
    assert_eq!(result.entity, entity);
    assert_eq!(result.region.as_deref(), Some("head"));

    let result = hit_test_ex(&world, root, PointF::new(50.0, 75.0));
    assert!(result.is_some());
    let result = result.unwrap();
    assert_eq!(result.entity, entity);
    assert_eq!(result.region.as_deref(), Some("body"));
}

/// 当たるたびに領域の名前を写さず、表が持つ同じ文字列を共有して返す。
#[test]
fn test_hit_test_ex_shares_region_name_across_hits() {
    let mut world = World::new();
    let region_map = HitRegionMap::builder()
        .rect("head", 0.0, 0.0, 100.0, 100.0)
        .build()
        .unwrap();
    let entity = world
        .spawn((
            make_global_arrangement(0.0, 0.0, 100.0, 100.0),
            HitTest::named_regions(),
            region_map,
        ))
        .id();
    let root = world.spawn_empty().id();
    world.entity_mut(root).add_children(&[entity]);

    let first = hit_test_ex(&world, root, PointF::new(10.0, 10.0))
        .and_then(|r| r.region)
        .expect("名前つきの当たり");
    let second = hit_test_ex(&world, root, PointF::new(90.0, 90.0))
        .and_then(|r| r.region)
        .expect("名前つきの当たり");
    assert_eq!(&*first, "head");
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

/// hit_test_ex: Bounds モードでは region: None
#[test]
fn test_hit_test_ex_bounds_mode() {
    let mut world = World::new();

    let entity = world
        .spawn((
            make_global_arrangement(0.0, 0.0, 100.0, 100.0),
            HitTest::bounds(),
        ))
        .id();

    let root = world.spawn_empty().id();
    world.entity_mut(root).add_children(&[entity]);

    let result = hit_test_ex(&world, root, PointF::new(50.0, 50.0));
    assert!(result.is_some());
    let result = result.unwrap();
    assert_eq!(result.entity, entity);
    assert_eq!(result.region, None);
}

// ========================================================================
// hit_test_in_window_ex テスト
// ========================================================================

/// hit_test_in_window_ex: クライアント座標変換 + リージョン名
#[test]
fn test_hit_test_in_window_ex_with_region() {
    let mut world = World::new();

    let region_map = HitRegionMap::builder()
        .rect("button", 0.0, 0.0, 100.0, 50.0)
        .build()
        .unwrap();

    let window = world
        .spawn((
            make_global_arrangement(100.0, 200.0, 500.0, 500.0),
            WindowPos {
                position: Some(Point { x: 100, y: 200 }),
                size: Some(SizeI {
                    width: 400,
                    height: 300,
                }),
                ..Default::default()
            },
        ))
        .id();

    let widget = world
        .spawn((
            make_global_arrangement(150.0, 250.0, 250.0, 300.0), // 100x50
            HitTest::named_regions(),
            region_map,
        ))
        .id();

    world.entity_mut(window).add_children(&[widget]);

    // クライアント (50, 50) → スクリーン (150, 250)
    let result = hit_test_in_window_ex(&world, window, PointF::new(50.0, 50.0));
    assert!(result.is_some());
    let result = result.unwrap();
    assert_eq!(result.entity, widget);
    assert_eq!(result.region.as_deref(), Some("button"));
}

/// hit_test_in_window_ex: 生成時の既定の位置（`CW_USEDEFAULT`）は足さない
/// （足すと画面座標が i32::MIN 近くへ飛び、当たるはずの所で外れる）。`screen_point` と同じ規則。
#[test]
fn test_hit_test_in_window_ex_default_position_adds_nothing() {
    let mut world = World::new();

    let window = world
        .spawn((
            make_global_arrangement(0.0, 0.0, 400.0, 300.0),
            WindowPos::default(),
        ))
        .id();
    let widget = world
        .spawn((
            make_global_arrangement(0.0, 0.0, 100.0, 50.0),
            HitTest::default(),
        ))
        .id();
    world.entity_mut(window).add_children(&[widget]);

    let result = hit_test_in_window_ex(&world, window, PointF::new(50.0, 25.0));
    assert_eq!(result.map(|r| r.entity), Some(widget));
}
