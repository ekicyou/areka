//! 描画面の入れ物の共有の控え（WARP）。上限と古い物からの捨て、DC の合い、`SurfaceGraphics` が外れる・
//! 消える・上書きされる道での移し、装置の失いと作り直しでの空け。

use super::*;
use crate::bindings::{ID2D1Bitmap1, ID2D1DeviceContext};
use crate::ecs::graphics::visual::emit_test_support::warp_dc;
use crate::ecs::graphics::{GraphicsCore, init_graphics_core, invalidate_dependent_components};
use crate::ecs::world::FrameCount;
use windows_core::Interface;

fn made(dc: &ID2D1DeviceContext, size: (u32, u32)) -> SurfaceComposite {
    SurfaceComposite::new(dc, size).unwrap()
}

fn bitmaps(pool: &SurfaceCompositePool) -> Vec<ID2D1Bitmap1> {
    pool.items().iter().map(|c| c.bitmap().clone()).collect()
}

#[test]
fn pool_keeps_at_most_cap_and_drops_the_oldest() {
    let dc = warp_dc();
    let mut pool = SurfaceCompositePool::default();
    let all: Vec<_> = (0..=SurfaceCompositePool::CAP)
        .map(|_| made(&dc, (4, 4)))
        .collect();
    let kept: Vec<_> = all[1..].iter().map(|c| c.bitmap().clone()).collect();
    for c in all {
        pool.put(c);
    }
    assert_eq!(pool.items().len(), SurfaceCompositePool::CAP);
    assert_eq!(bitmaps(&pool), kept, "最も古い 1 つだけを捨てる");
}

#[test]
fn take_drops_containers_of_other_device_contexts() {
    let (dc, other) = (warp_dc(), warp_dc());
    let mut pool = SurfaceCompositePool::default();
    pool.put(made(&other, (4, 4)));
    assert!(
        pool.take(&dc, (4, 4)).is_none(),
        "ほかの DC の入れ物は渡さない"
    );
    assert!(pool.items().is_empty(), "合わない入れ物はその場で捨てる");

    let mine = made(&dc, (4, 4));
    let bitmap = mine.bitmap().clone();
    pool.put(mine);
    pool.put(made(&other, (4, 4)));
    let got = pool.take(&dc, (4, 4)).expect("同じ DC の入れ物を渡す");
    assert_eq!(got.bitmap(), &bitmap);
    assert!(pool.items().is_empty());
}

#[test]
fn take_prefers_a_container_the_size_fits() {
    let dc = warp_dc();
    let mut pool = SurfaceCompositePool::default();
    let big = made(&dc, (20, 20));
    let big_bitmap = big.bitmap().clone();
    pool.put(big);
    pool.put(made(&dc, (4, 4)));
    let got = pool.take(&dc, (16, 8)).unwrap();
    assert_eq!(got.bitmap(), &big_bitmap, "収まる入れ物を先に渡す");
    let rest = pool
        .take(&dc, (16, 8))
        .expect("収まらなくても渡す（伸ばすのは呼び手）");
    assert_eq!(rest.size(), (4, 4));
}

type Discard = fn(&mut World, Entity);

fn with_parts(world: &mut World, dc: &ID2D1DeviceContext) -> (Entity, Vec<ID2D1Bitmap1>) {
    let sg = SurfaceGraphics {
        composite: Some(made(dc, (8, 8))),
        spare: Some(made(dc, (6, 6))),
        ..Default::default()
    };
    let held = [&sg.composite, &sg.spare]
        .into_iter()
        .flatten()
        .map(|c| c.bitmap().clone())
        .collect();
    (world.spawn(sg).id(), held)
}

#[test]
fn removing_despawning_or_replacing_moves_composite_and_spare_to_pool() {
    let dc = warp_dc();
    let ways: [(&str, Discard); 3] = [
        ("remove", |w, e| {
            w.entity_mut(e).remove::<SurfaceGraphics>();
        }),
        ("despawn", |w, e| {
            w.despawn(e);
        }),
        ("insert", |w, e| {
            w.entity_mut(e).insert(SurfaceGraphics::default());
        }),
    ];
    for (way, discard) in ways {
        let mut world = World::new();
        world.init_resource::<SurfaceCompositePool>();
        let (entity, held) = with_parts(&mut world, &dc);
        discard(&mut world, entity);
        let mut moved = bitmaps(world.resource::<SurfaceCompositePool>());
        moved.sort_by_key(|b| b.as_raw() as usize);
        let mut held = held;
        held.sort_by_key(|b| b.as_raw() as usize);
        assert_eq!(moved, held, "{way}: 入れ物と控えの両方を移す");
    }
}

#[test]
fn discard_without_pool_drops_the_containers() {
    let dc = warp_dc();
    let mut world = World::new();
    let (entity, _) = with_parts(&mut world, &dc);
    world.despawn(entity);
    assert!(world.get_resource::<SurfaceCompositePool>().is_none());
}

#[test]
fn device_loss_and_a_new_core_empty_the_pool() {
    let dc = warp_dc();
    let mut world = World::new();
    world.insert_resource(FrameCount::default());
    world.init_resource::<SurfaceCompositePool>();
    let refill = |world: &mut World| {
        world
            .resource_mut::<SurfaceCompositePool>()
            .put(made(&dc, (4, 4)));
        assert_eq!(world.resource::<SurfaceCompositePool>().items().len(), 1);
    };

    refill(&mut world);
    let mut init = Schedule::default();
    init.add_systems(init_graphics_core);
    init.run(&mut world);
    assert!(world.resource::<GraphicsCore>().is_valid());
    assert!(
        world.resource::<SurfaceCompositePool>().items().is_empty(),
        "装置を作ったら空ける"
    );

    refill(&mut world);
    world.resource_mut::<GraphicsCore>().invalidate();
    let mut lost = Schedule::default();
    lost.add_systems(invalidate_dependent_components);
    lost.run(&mut world);
    assert!(
        world.resource::<SurfaceCompositePool>().items().is_empty(),
        "装置の失いで空ける"
    );
}
