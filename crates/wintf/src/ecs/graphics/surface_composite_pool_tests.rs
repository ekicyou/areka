//! 描画面の入れ物の共有の控え（WARP）。上限と古い物からの捨て、DC の合い、`SurfaceGraphics` が外れる・
//! 消える・上書きされる道での移し、装置の失いと作り直しでの空け。

use super::*;
use crate::bindings::{ID2D1Bitmap1, ID2D1DeviceContext};
use crate::ecs::graphics::composite::made;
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

/// 部品を外して足し直す回と、持ち主を消して起こし直す回を `cycles` 回、温めの後に繰り返して作った数。
/// `pooled` が偽なら共有の控えを置かない（較正: 毎回作る）。
fn remake_cycle(pooled: bool, cycles: usize) -> (made::Made, made::Made) {
    use crate::ecs::graphics::prepare_composite;
    let dc = warp_dc();
    let mut world = World::new();
    if pooled {
        world.init_resource::<SurfaceCompositePool>();
    }
    let prepare = |world: &mut World, e: Entity, size: (u32, u32)| {
        let mut pool = world.remove_resource::<SurfaceCompositePool>();
        let mut sg = world.get_mut::<SurfaceGraphics>(e).unwrap();
        let c = prepare_composite(&mut sg, pool.as_mut(), &dc, size).unwrap();
        *sg.composite_slot() = Some(c);
        if let Some(pool) = pool {
            world.insert_resource(pool);
        }
    };
    let part = world.spawn(SurfaceGraphics::default()).id();
    let mut owner = world.spawn(SurfaceGraphics::default()).id();
    let (warm, ()) = made::during(|| {
        prepare(&mut world, part, (64, 48));
        prepare(&mut world, owner, (64, 48));
    });
    let sizes = [(40, 20), (64, 48), (8, 30), (50, 10)];
    let (steady, ()) = made::during(|| {
        for i in 0..cycles {
            world.entity_mut(part).remove::<SurfaceGraphics>();
            world.entity_mut(part).insert(SurfaceGraphics::default());
            prepare(&mut world, part, sizes[i % sizes.len()]);
            world.despawn(owner);
            owner = world.spawn(SurfaceGraphics::default()).id();
            prepare(&mut world, owner, sizes[(i + 1) % sizes.len()]);
        }
    });
    (warm, steady)
}

#[test]
fn readding_parts_and_repromoting_owners_make_no_bitmap_after_warm_up() {
    let bitmaps = |n| made::Made {
        bitmaps: n,
        ..Default::default()
    };
    let (warm, steady) = remake_cycle(true, 12);
    assert_eq!(
        warm,
        bitmaps(4),
        "較正: 温めは入れ物 2 つ（絵と 1×1 の写し先）"
    );
    assert_eq!(steady, bitmaps(0), "温めの後は共有の控えから取り、作らない");
    let (_, unpooled) = remake_cycle(false, 12);
    assert_eq!(
        unpooled,
        bitmaps(48),
        "較正: 控えが無ければ 1 回ごとに 2 枚作る"
    );
}

/// 持ち主の中身が空になって描画面を放す回（木が外れて片づけの係が空ける）と、中身が戻って描画面を付け直し
/// 入れ物を用意する回を `cycles` 回、温めの後に繰り返して作った数。`pooled` が偽なら共有の控えを置かない
/// （較正: 毎回作る）。
fn empty_refill_cycle(pooled: bool, cycles: usize) -> (made::Made, made::Made) {
    use crate::ecs::graphics::tests::surface_composite_lifetime_tests::make_surface;
    use crate::ecs::graphics::wuc_resource::WucGraphicsResource;
    use crate::ecs::graphics::{
        DrawTree, SurfaceCreationStats, VisualGraphics, cleanup_surface_on_commandlist_removed,
        prepare_composite,
    };
    // SAFETY: スレッドの COM 初期化だけ。S_FALSE / RPC_E_CHANGED_MODE は無視してよい。
    unsafe {
        let _ = crate::bindings::CoInitializeEx(
            std::ptr::null_mut(),
            crate::bindings::COINIT_MULTITHREADED as u32,
        );
    }
    let core = GraphicsCore::new().unwrap();
    let resource = WucGraphicsResource::new(core.d2d_device().unwrap().get()).unwrap();
    let (surface, brush) = make_surface(&resource, 64, 48);
    let dc = warp_dc();
    let mut world = World::new();
    world.init_resource::<SurfaceCreationStats>();
    if pooled {
        world.init_resource::<SurfaceCompositePool>();
    }
    let mut cleanup = Schedule::default();
    cleanup.add_systems(cleanup_surface_on_commandlist_removed);
    let owner = world
        .spawn((
            VisualGraphics::default(),
            SurfaceGraphics::new(surface.clone(), brush.clone(), (64, 48)),
            DrawTree::default(),
        ))
        .id();
    let fill = |world: &mut World, size: (u32, u32)| {
        let mut pool = world.remove_resource::<SurfaceCompositePool>();
        let mut sg = world.get_mut::<SurfaceGraphics>(owner).unwrap();
        if !sg.is_valid() {
            sg.set_surface(surface.clone(), brush.clone(), size);
        }
        let c = prepare_composite(&mut sg, pool.as_mut(), &dc, size).unwrap();
        *sg.composite_slot() = Some(c);
        if let Some(pool) = pool {
            world.insert_resource(pool);
        }
        world.entity_mut(owner).insert(DrawTree::default());
    };
    let (warm, ()) = made::during(|| fill(&mut world, (64, 48)));
    let sizes = [(40, 20), (64, 48), (8, 30), (50, 10)];
    let (steady, ()) = made::during(|| {
        for i in 0..cycles {
            world.entity_mut(owner).remove::<DrawTree>();
            cleanup.run(&mut world);
            assert!(!world.get::<SurfaceGraphics>(owner).unwrap().is_valid());
            fill(&mut world, sizes[i % sizes.len()]);
        }
    });
    (warm, steady)
}

#[test]
fn emptying_and_refilling_an_owner_makes_no_bitmap_after_warm_up() {
    let bitmaps = |n| made::Made {
        bitmaps: n,
        ..Default::default()
    };
    let (warm, steady) = empty_refill_cycle(true, 12);
    assert_eq!(
        warm,
        bitmaps(2),
        "較正: 温めは入れ物 1 つ（絵と 1×1 の写し先）"
    );
    assert_eq!(
        steady,
        bitmaps(0),
        "温めの後は空けた入れ物を共有の控えから取り、作らない"
    );
    let (_, unpooled) = empty_refill_cycle(false, 12);
    assert_eq!(
        unpooled,
        bitmaps(24),
        "較正: 控えが無ければ 1 回ごとに 2 枚作る"
    );
}
