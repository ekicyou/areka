//! `HitTestMode::SurfaceAlpha` と `surface_alpha_at`（実 GPU の入れ物）

use super::tests::make_global_arrangement;
use super::*;
use crate::bindings::{
    COINIT_MULTITHREADED, CoInitializeEx, D2D_RECT_F, D2D1_COLOR_F,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, DirectXAlphaMode, DirectXPixelFormat, ICompositionSurface,
    Size,
};
use crate::com::shared::{CompositionDrawingSurface, CompositionSurfaceBrush, D2D1DeviceContext};
use crate::ecs::graphics::composite::SurfaceComposite;
use crate::ecs::graphics::{
    AlphaRead, AutoPromotion, GraphicsCore, Phase, PlacementKind, SurfaceGraphics, SurfaceInsets,
    SurfacePlacement, WucGraphicsResource, over, surface_alpha_at,
};
use crate::ecs::types::{InsetsPx, Point};
use log_capture_kit::count_levels;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

const SIZE: (u32, u32) = (8, 8);
/// 4 辺とも違う幅。
const EDGES: InsetsPx = InsetsPx {
    left: 3,
    top: 2,
    right: 4,
    bottom: 1,
};

struct Gpu {
    core: GraphicsCore,
    resource: WucGraphicsResource,
    dc: D2D1DeviceContext,
}

fn gpu() -> Gpu {
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(core::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let core = GraphicsCore::new().expect("GraphicsCore");
    let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get()).expect("WUC");
    let dc = core
        .d2d_device()
        .unwrap()
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("DC");
    Gpu { core, resource, dc }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

/// `area` を α `alpha` の白で塗って 1 度合成した入れ物を持つ描画面（実 GPU の装置）。
fn surface(gpu: &Gpu, size: (u32, u32), area: D2D_RECT_F, alpha: f32) -> SurfaceGraphics {
    painted(gpu, size, &[(area, alpha)])
}

/// `areas` を順に白で塗って 1 度合成した入れ物を持つ描画面（実 GPU の装置）。
fn painted(gpu: &Gpu, size: (u32, u32), areas: &[(D2D_RECT_F, f32)]) -> SurfaceGraphics {
    let drawing = gpu
        .resource
        .graphics_device()
        .expect("graphics_device")
        .get()
        .CreateDrawingSurface(
            Size {
                width: size.0 as f32,
                height: size.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
        .expect("CreateDrawingSurface");
    let brush = gpu
        .resource
        .compositor()
        .expect("compositor")
        .get()
        .CreateSurfaceBrushWithSurface(&drawing.cast::<ICompositionSurface>().unwrap())
        .expect("brush");
    let mut sg = SurfaceGraphics::new(
        CompositionDrawingSurface::new(drawing),
        CompositionSurfaceBrush::new(brush),
        size,
    );
    let dc = gpu.dc.get();
    // SAFETY: Windows API 境界。同じ DC で命令の列を 1 本記録して閉じる。
    let list = unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        for (area, alpha) in areas {
            let color = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: *alpha,
            };
            let b = dc.CreateSolidColorBrush(&color, None).unwrap();
            dc.FillRectangle(area, &b);
        }
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None);
        list.Close().ok().unwrap();
        list
    };
    let mut comp = SurfaceComposite::new(dc, size).expect("入れ物");
    comp.compose(dc, Matrix3x2::identity(), Some(&list), &[])
        .expect("合成");
    *sg.composite_slot() = Some(comp);
    sg
}

fn world_with(gpu: Gpu, sg: SurfaceGraphics, ga: GlobalArrangement) -> (World, Entity) {
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let owner = world.spawn((sg, HitTest::surface_alpha(), ga)).id();
    (world, owner)
}

/// 左半分が不透明な 8×8 の持ち主を (10, 20) に置いた World。
fn world_with_owner() -> (World, Entity) {
    let gpu = gpu();
    let sg = surface(&gpu, SIZE, rect(0.0, 0.0, 4.0, 8.0), 1.0);
    world_with(gpu, sg, make_global_arrangement(10.0, 20.0, 18.0, 28.0))
}

#[test]
fn opaque_pixel_hits_and_transparent_pixel_does_not() {
    let (world, owner) = world_with_owner();
    assert!(hit_test_entity(&world, owner, PointF::new(11.5, 21.5)));
    assert!(!hit_test_entity(&world, owner, PointF::new(15.5, 21.5)));
    assert_eq!(surface_alpha_at(&world, owner, 1, 1), AlphaRead::Alpha(255));
    assert_eq!(surface_alpha_at(&world, owner, 5, 1), AlphaRead::Alpha(0));
    assert_eq!(surface_alpha_at(&world, owner, 8, 0), AlphaRead::Outside);
}

#[test]
fn same_point_and_generation_does_not_read_gpu_again() {
    let (world, owner) = world_with_owner();
    let reads = || {
        world
            .get::<SurfaceGraphics>(owner)
            .unwrap()
            .composite()
            .unwrap()
            .gpu_reads()
    };
    surface_alpha_at(&world, owner, 2, 2);
    let first = reads();
    assert_eq!(first, 1);
    surface_alpha_at(&world, owner, 2, 2);
    assert_eq!(reads(), first);
}

#[test]
fn alpha_below_half_does_not_hit() {
    let gpu = gpu();
    let sg = surface(&gpu, SIZE, rect(0.0, 0.0, 8.0, 8.0), 0.4);
    let (world, owner) = world_with(gpu, sg, make_global_arrangement(0.0, 0.0, 8.0, 8.0));
    assert!(!hit_test_entity(&world, owner, PointF::new(3.0, 3.0)));
}

#[test]
fn active_auto_descendant_is_overlaid() {
    let gpu = gpu();
    // 持ち主は全体が α 0.3、上げた子は (4, 0) に 4×4 で全体が α 0.3。
    let parent = surface(&gpu, SIZE, rect(0.0, 0.0, 8.0, 8.0), 0.3);
    let child = surface(&gpu, (4, 4), rect(0.0, 0.0, 4.0, 4.0), 0.3);
    let preparing = surface(&gpu, (4, 4), rect(0.0, 0.0, 4.0, 4.0), 1.0);
    let (mut world, owner) = world_with(gpu, parent, make_global_arrangement(0.0, 0.0, 8.0, 8.0));
    let auto = |origin_px| {
        SurfacePlacement(PlacementKind::Auto {
            origin_px,
            size_px: (4, 4),
        })
    };
    let node = world.spawn(ChildOf(owner)).id();
    world.spawn((
        ChildOf(node),
        child,
        auto((4, 0)),
        AutoPromotion::in_phase(Phase::Active),
    ));
    // 用意中の子はまだ親の描画面に描かれているので重ねない。
    world.spawn((
        ChildOf(owner),
        preparing,
        auto((0, 4)),
        AutoPromotion::in_phase(Phase::Preparing),
    ));

    let AlphaRead::Alpha(alone) = surface_alpha_at(&world, owner, 1, 1) else {
        panic!("読めない");
    };
    assert!(alone.abs_diff(77) <= 1, "alone={alone}");
    assert_eq!(
        surface_alpha_at(&world, owner, 5, 1),
        AlphaRead::Alpha(over(alone, alone))
    );
    assert_eq!(
        surface_alpha_at(&world, owner, 1, 5),
        AlphaRead::Alpha(alone)
    );
    assert!(!hit_test_entity(&world, owner, PointF::new(1.0, 1.0)));
    // 0.3 と 0.3 を重ねた 0.51 は当たる。
    assert!(hit_test_entity(&world, owner, PointF::new(5.0, 1.0)));
}

/// 子の原点は余白を含む描画面の画素なので、余白のある持ち主では外形の座標に（左, 上）を足して引く。
#[test]
fn an_auto_descendant_under_insets_is_hit_where_the_surface_holds_it() {
    let gpu = gpu();
    let size = (
        SIZE.0 + (EDGES.left + EDGES.right) as u32,
        SIZE.1 + (EDGES.top + EDGES.bottom) as u32,
    );
    let whole = rect(0.0, 0.0, size.0 as f32, size.1 as f32);
    let parent = surface(&gpu, size, whole, 0.3);
    let child = surface(&gpu, (4, 4), rect(0.0, 0.0, 4.0, 4.0), 0.3);
    let (mut world, owner) = world_with(gpu, parent, make_global_arrangement(0.0, 0.0, 8.0, 8.0));
    world.entity_mut(owner).insert(SurfaceInsets(EDGES));
    world.spawn((
        ChildOf(owner),
        child,
        SurfacePlacement(PlacementKind::Auto {
            origin_px: (4, 0),
            size_px: (4, 4),
        }),
        AutoPromotion::in_phase(Phase::Active),
    ));

    // 描画面の [4, 8) × [0, 4) は、外形の座標の [1, 5) × [-2, 2)。
    for (x, y, want) in [
        (1, -2, true),
        (4, 1, true),
        (0, -2, false),
        (5, 1, false),
        (1, 2, false),
    ] {
        assert_eq!(surface_alpha_hits(&world, owner, x, y), want, "({x}, {y})");
    }
}

#[test]
fn unreadable_misses_and_logs_once_while_unreadable() {
    let (mut world, owner) = world_with_owner();
    let core = world.remove_resource::<GraphicsCore>().unwrap();
    let point = PointF::new(11.5, 21.5);
    let (hits, levels) = count_levels(|| {
        [
            hit_test_entity(&world, owner, point),
            hit_test_entity(&world, owner, point),
        ]
    });
    assert_eq!(hits, [false, false]);
    assert_eq!(levels.error, 1);

    // 読めたら印を戻し、また読めなくなれば 1 件。
    world.insert_resource(core);
    assert!(hit_test_entity(&world, owner, point));
    world.remove_resource::<GraphicsCore>();
    let (hit, levels) = count_levels(|| hit_test_entity(&world, owner, point));
    assert!(!hit);
    assert_eq!(levels.error, 1);
}

#[test]
fn unreadable_mark_lives_with_the_owner() {
    let (mut first, owner) = world_with_owner();
    let (mut second, other) = world_with_owner();
    first.remove_resource::<GraphicsCore>();
    second.remove_resource::<GraphicsCore>();
    let point = PointF::new(11.5, 21.5);
    let ((), levels) = count_levels(|| {
        hit_test_entity(&first, owner, point);
        hit_test_entity(&second, other, point);
    });
    assert_eq!(levels.error, 2, "World ごとに 1 件");

    // 読めない間に消えた持ち主の後の新しい持ち主は、また 1 件。
    first.despawn(owner);
    let sg = first.spawn(SurfaceGraphics::default()).id();
    let ga = make_global_arrangement(10.0, 20.0, 18.0, 28.0);
    first.entity_mut(sg).insert((HitTest::surface_alpha(), ga));
    let (hit, levels) = count_levels(|| hit_test_entity(&first, sg, point));
    assert!(!hit);
    assert_eq!(levels.error, 1);
}

/// 描画面の画素 (x, y) の α を 128 にするか（しなければ 127）。1 画素ずれても左右・上下を取り違えても答えが変わる並び。
fn strong(x: i32, y: i32) -> bool {
    (x * 7 + y * 11) % 5 < 2
}

/// 全部の画素の α が 127 か 128 の、`size` の描画面。
fn halves(gpu: &Gpu, size: (u32, u32)) -> SurfaceGraphics {
    let areas: Vec<_> = (0..size.1 as i32)
        .flat_map(|y| (0..size.0 as i32).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (l, t) = (x as f32, y as f32);
            let alpha = if strong(x, y) { 128.0 } else { 127.0 };
            (rect(l, t, l + 1.0, t + 1.0), alpha / 255.0)
        })
        .collect();
    painted(gpu, size, &areas)
}

/// (10, 20) に置いた大きさ `extent` の、余白 [`EDGES`] の持ち主。描画面は切り上げの大きさ ＋ 余白。
fn owner_with_insets(extent: (f32, f32)) -> (World, Entity, (i32, i32)) {
    let gpu = gpu();
    let size = (
        extent.0.ceil() as u32 + (EDGES.left + EDGES.right) as u32,
        extent.1.ceil() as u32 + (EDGES.top + EDGES.bottom) as u32,
    );
    let sg = halves(&gpu, size);
    let ga = make_global_arrangement(10.0, 20.0, 10.0 + extent.0, 20.0 + extent.1);
    let (mut world, owner) = world_with(gpu, sg, ga);
    world.entity_mut(owner).insert(SurfaceInsets(EDGES));
    (world, owner, (size.0 as i32, size.1 as i32))
}

/// 窓から辿っても 1 つだけで引いても、余白の中の α 127 は抜け 128 は当たり、描画面の外は当たらない。
#[test]
fn insets_are_hit_by_the_pixel_drawn_there() {
    for extent in [(8.0, 8.0), (7.4, 7.6)] {
        let (mut world, owner, (w, h)) = owner_with_insets(extent);
        let outline = make_global_arrangement(10.0, 20.0, 10.0 + extent.0, 20.0 + extent.1);
        let pos = WindowPos {
            position: Some(Point { x: 10, y: 20 }),
            ..Default::default()
        };
        let window = world.spawn((HitTest::none(), outline, pos)).id();
        world.entity_mut(owner).insert(ChildOf(window));
        for y in -5..14 {
            for x in -6..16 {
                let (px, py) = (x + EDGES.left, y + EDGES.top);
                let inside = (0..w).contains(&px) && (0..h).contains(&py);
                let want = inside && strong(px, py);
                let client = PointF::new(x as f32, y as f32);
                let got = hit_test_in_window(&world, window, client) == Some(owner);
                assert_eq!(got, want, "{extent:?} client ({x}, {y})");
                assert_eq!(surface_alpha_hits(&world, owner, x, y), want, "({x}, {y})");
            }
        }
    }
}

/// 端数の点は負の側でも切り下げる（-0.5 は外形の画素 0 でなく余白の画素）。
#[test]
fn a_fractional_point_reads_the_pixel_it_lies_in() {
    let (world, owner, _) = owner_with_insets((8.0, 8.0));
    for (x, px) in [
        (-3.0, Some(0)),
        (-3.01, None),
        (-1.5, Some(1)),
        (-1.0, Some(2)),
        (-0.5, Some(2)),
        (0.0, Some(3)),
        (0.5, Some(3)),
        (7.99, Some(10)),
        (8.0, Some(11)),
        (11.99, Some(14)),
        (12.0, None),
    ] {
        for y in 0..8 {
            let got = hit_test_entity(&world, owner, PointF::new(10.0 + x, 20.0 + y as f32));
            let want = px.is_some_and(|px| strong(px, y + EDGES.top));
            assert_eq!(got, want, "x={x} y={y}");
        }
    }
}

#[test]
fn a_fractional_negative_y_reads_the_row_it_lies_in() {
    let (world, owner, _) = owner_with_insets((8.0, 8.0));
    for (y, py) in [
        (-2.0, Some(0)),
        (-2.01, None),
        (-1.5, Some(0)),
        (-1.0, Some(1)),
        (-0.5, Some(1)),
        (0.0, Some(2)),
        (8.99, Some(10)),
        (9.0, None),
    ] {
        for x in 0..8 {
            let got = hit_test_entity(&world, owner, PointF::new(10.0 + x as f32, 20.0 + y));
            let want = py.is_some_and(|py| strong(x + EDGES.left, py));
            assert_eq!(got, want, "x={x} y={y}");
        }
    }
}

/// 余白が無いか 0 なら、答えも GPU の読みも同じで、外形の外は読まない。
#[test]
fn without_insets_nothing_outside_the_outline_is_read() {
    let run = |insets: Option<SurfaceInsets>| {
        let gpu = gpu();
        let sg = halves(&gpu, SIZE);
        let ga = make_global_arrangement(10.0, 20.0, 18.0, 28.0);
        let (mut world, owner) = world_with(gpu, sg, ga);
        if let Some(insets) = insets {
            world.entity_mut(owner).insert(insets);
        }
        let mut hits = Vec::new();
        for y in -2..11 {
            for x in -2..11 {
                let inside = (0..8).contains(&x) && (0..8).contains(&y);
                let point = PointF::new(10.0 + x as f32, 20.0 + y as f32);
                let got = hit_test_entity(&world, owner, point);
                assert_eq!(got, inside && strong(x, y), "({x}, {y})");
                assert_eq!(surface_alpha_hits(&world, owner, x, y), got, "({x}, {y})");
                hits.push(got);
            }
        }
        let surface = world.get::<SurfaceGraphics>(owner).unwrap();
        (hits, surface.composite().unwrap().gpu_reads())
    };
    let plain = run(None);
    assert_eq!(plain.1, 64);
    assert_eq!(run(Some(SurfaceInsets::default())), plain);
}

/// 外接枠が空の持ち主は描画面を持たないので、余白が在っても当たらず、読めない記録も出さない。
#[test]
fn an_empty_owner_misses_quietly_even_with_insets() {
    let mut world = World::new();
    let parts = (
        SurfaceGraphics::default(),
        HitTest::surface_alpha(),
        make_global_arrangement(10.0, 20.0, 10.0, 28.0),
        SurfaceInsets(EDGES),
    );
    let owner = world.spawn(parts).id();
    let point = PointF::new(9.0, 21.0);
    let (hit, levels) = count_levels(|| hit_test_entity(&world, owner, point));
    assert!(!hit);
    assert_eq!(levels.error, 0);
}

#[test]
fn a_point_too_far_to_add_the_insets_misses() {
    let (world, owner, _) = owner_with_insets((8.0, 8.0));
    for far in [i32::MIN, i32::MAX] {
        assert!(!surface_alpha_hits(&world, owner, far, 0));
        assert!(!surface_alpha_hits(&world, owner, 0, far));
    }
}
