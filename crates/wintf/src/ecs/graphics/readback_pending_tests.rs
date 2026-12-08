//! 待たない全体の読み戻し（`enqueue_surface_read`）。実 GPU の装置で合成した入れ物を読む。

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::bindings::{D2D_RECT_F, D2D1_COLOR_F, ID2D1DeviceContext};
use crate::bindings::{DirectXAlphaMode, DirectXPixelFormat};
use crate::bindings::{ICompositionSurface, Size};
use crate::ecs::graphics::color::{SurfaceTone, linear_to_srgb};
use windows_numerics::Matrix3x2;

use super::super::WucGraphicsResource;
use bevy_ecs::system::SystemState;

const SIZE: (u32, u32) = (8, 8);
const RED: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 1.0,
    g: 0.0,
    b: 0.0,
    a: 0.5,
};
const GREEN: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.0,
    g: 1.0,
    b: 0.0,
    a: 0.6,
};

struct Gpu {
    core: GraphicsCore,
    resource: WucGraphicsResource,
    dc: ID2D1DeviceContext,
}

fn gpu() -> Gpu {
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let core = GraphicsCore::new().expect("GraphicsCore");
    let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get()).expect("WUC");
    // SAFETY: Windows API 境界。有効な装置から DC を作るだけ。
    let dc = unsafe {
        core.d2d_device()
            .unwrap()
            .get()
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
    }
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

/// 描画面だけを持つ（まだ合成していない）部品。
fn blank(gpu: &Gpu, size: (u32, u32)) -> SurfaceGraphics {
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
    SurfaceGraphics::new(
        crate::com::shared::CompositionDrawingSurface::new(drawing),
        crate::com::shared::CompositionSurfaceBrush::new(brush),
        size,
    )
}

/// `fills` を順に塗った命令の列で入れ物を合成し直す。
fn compose(
    dc: &ID2D1DeviceContext,
    sg: &mut SurfaceGraphics,
    fills: &[(D2D_RECT_F, D2D1_COLOR_F)],
) {
    // SAFETY: Windows API 境界。同じ DC で命令の列を 1 本記録して閉じる。
    let list = unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        for (area, color) in fills {
            let b = dc.CreateSolidColorBrush(color, None).unwrap();
            dc.FillRectangle(area, &b);
        }
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None);
        list.Close().ok().unwrap();
        list
    };
    let size = sg.size;
    let slot = sg.composite_slot();
    if slot.is_none() {
        *slot = Some(SurfaceComposite::new(dc, size).expect("入れ物"));
    }
    slot.as_mut()
        .unwrap()
        .compose(dc, Matrix3x2::identity(), Some(&list), &[])
        .expect("合成");
}

fn surface(gpu: &Gpu, size: (u32, u32), fills: &[(D2D_RECT_F, D2D1_COLOR_F)]) -> SurfaceGraphics {
    surface_in(gpu, size, fills, ComposeMode::U8)
}

/// 合成の色空間 `mode` の入れ物で `fills` を合成した描画面。
fn surface_in(
    gpu: &Gpu,
    size: (u32, u32),
    fills: &[(D2D_RECT_F, D2D1_COLOR_F)],
    mode: ComposeMode,
) -> SurfaceGraphics {
    let mut sg = blank(gpu, size);
    let mut comp = SurfaceComposite::new(&gpu.dc, size).expect("入れ物");
    comp.set_tone(SurfaceTone {
        mode,
        white_scale: 1.0,
    })
    .expect("合成の色空間の入れ物");
    *sg.composite_slot() = Some(comp);
    compose(&gpu.dc, &mut sg, fills);
    sg
}

fn read_all(world: &mut World, owner: Entity) -> Vec<u8> {
    let mut state = SystemState::<SurfaceReadback>::new(world);
    match state.get(world).unwrap().read_all(owner) {
        SurfaceImage::Pixels { bytes, .. } => bytes,
        SurfaceImage::Unreadable => panic!("読めない"),
    }
}

/// 有界に覗く（WARP でも GPU の終わりは短い・上限は約 5 秒）。
fn poll(pending: &PendingSurfaceRead) -> Vec<u8> {
    for _ in 0..5000 {
        if let Some(bytes) = pending.try_finish().expect("try_finish") {
            return bytes;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("try_finish が有界の回数の内に読めない");
}

fn at(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]
}

#[test]
fn finish_matches_read_all_byte_for_byte() {
    let gpu = gpu();
    let sg = surface(
        &gpu,
        SIZE,
        &[
            (rect(0.0, 0.0, 8.0, 8.0), RED),
            (rect(2.0, 1.0, 6.0, 5.0), GREEN),
        ],
    );
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let owner = world.spawn(sg).id();
    let pending = enqueue_surface_read(&world, owner)
        .expect("enqueue")
        .expect("合成済みなのに積めない");
    assert_eq!(pending.size(), SIZE);
    assert_eq!(
        pending.finish().expect("finish"),
        read_all(&mut world, owner)
    );
}

#[test]
fn finish_converts_by_the_base_compose_mode() {
    let gpu = gpu();
    let dim = D2D1_COLOR_F {
        r: 0.5,
        g: 0.0,
        b: 0.0,
        a: 0.5,
    };
    let srgb = surface(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), dim)]);
    let mut sg = surface(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), dim)]);
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let srgb = world.spawn(srgb).id();
    sg.composite_slot()
        .as_mut()
        .unwrap()
        .set_tone(SurfaceTone {
            mode: ComposeMode::F16,
            white_scale: 1.0,
        })
        .unwrap();
    compose(&gpu.dc, &mut sg, &[(rect(0.0, 0.0, 8.0, 8.0), dim)]);
    let linear = world.spawn(sg).id();
    let got = poll(&enqueue_surface_read(&world, linear).unwrap().unwrap());
    assert_eq!(got, read_all(&mut world, linear));
    assert_ne!(
        at(&got, SIZE.0, 0, 0),
        at(&read_all(&mut world, srgb), SIZE.0, 0, 0)
    );
}

#[test]
fn try_finish_answers_as_of_enqueue_after_none() {
    let gpu = gpu();
    let sg = surface(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), RED)]);
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let owner = world.spawn(sg).id();
    let before = read_all(&mut world, owner);
    let pending = enqueue_surface_read(&world, owner)
        .expect("enqueue")
        .expect("積めない");
    // 積んだ後に合成し直しても、答えは積んだ時点の画素。
    compose(
        &gpu.dc,
        &mut world.get_mut::<SurfaceGraphics>(owner).unwrap(),
        &[(rect(0.0, 0.0, 8.0, 8.0), GREEN)],
    );
    assert_ne!(read_all(&mut world, owner), before);
    assert_eq!(poll(&pending), before);
    assert_eq!(pending.finish().expect("finish"), before);
}

#[test]
fn promoted_descendant_overlay_matches_single_surface() {
    // 持ち主は全体が赤、上げた子は (4, 0) に 4×4 の緑。比べるのは全部を 1 枚に塗った描画面。
    let gpu = gpu();
    let parent = surface(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), RED)]);
    let child = surface(&gpu, (4, 4), &[(rect(0.0, 0.0, 4.0, 4.0), GREEN)]);
    let preparing = surface(&gpu, (4, 4), &[(rect(0.0, 0.0, 4.0, 4.0), GREEN)]);
    let whole = surface(
        &gpu,
        SIZE,
        &[
            (rect(0.0, 0.0, 8.0, 8.0), RED),
            (rect(4.0, 0.0, 8.0, 4.0), GREEN),
        ],
    );
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let owner = world.spawn(parent).id();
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
    let single = world.spawn(whole).id();

    let got = poll(&enqueue_surface_read(&world, owner).unwrap().unwrap());
    let want = read_all(&mut world, single);
    let alone = read_all(&mut world, owner);
    for (x, y) in [(1, 1), (5, 1), (6, 2), (1, 6), (6, 6)] {
        let (g, w) = (at(&got, SIZE.0, x, y), at(&want, SIZE.0, x, y));
        assert!(
            g.iter().zip(w).all(|(a, b)| a.abs_diff(b) <= 1),
            "({x}, {y}): got={g:?} want={w:?}"
        );
    }
    assert_ne!(
        at(&got, SIZE.0, 5, 1),
        at(&alone, SIZE.0, 5, 1),
        "子を重ねていない"
    );
}

#[test]
fn promoted_descendant_is_stacked_in_the_compose_mode() {
    // 赤 α=0.99 の上に黒 α=0.01 を重ねる。U8 は描くたびに 8 ビットへ丸め（252 → 249）、
    // F16 は線形の値のまま重ねて読みで 1 回だけ丸める。どちらも 1 枚に塗った描画面の読みとバイトで同じ。
    const DEEP: D2D1_COLOR_F = D2D1_COLOR_F {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 0.99,
    };
    const FAINT: D2D1_COLOR_F = D2D1_COLOR_F {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.01,
    };
    let gpu = gpu();
    let scenes = [ComposeMode::U8, ComposeMode::F16].map(|mode| {
        let parent = surface_in(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), DEEP)], mode);
        let child = surface_in(&gpu, (4, 4), &[(rect(0.0, 0.0, 4.0, 4.0), FAINT)], mode);
        let whole = surface_in(
            &gpu,
            SIZE,
            &[
                (rect(0.0, 0.0, 8.0, 8.0), DEEP),
                (rect(4.0, 0.0, 8.0, 4.0), FAINT),
            ],
            mode,
        );
        (mode, parent, child, whole)
    });
    let mut world = World::new();
    world.insert_resource(gpu.core);
    let mut answers = Vec::new();
    for (mode, parent, child, whole) in scenes {
        let owner = world.spawn(parent).id();
        world.spawn((
            ChildOf(owner),
            child,
            SurfacePlacement(PlacementKind::Auto {
                origin_px: (4, 0),
                size_px: (4, 4),
            }),
            AutoPromotion::in_phase(Phase::Active),
        ));
        let single = world.spawn(whole).id();
        let got = poll(&enqueue_surface_read(&world, owner).unwrap().unwrap());
        assert_eq!(got, read_all(&mut world, single), "{mode:?}");
        answers.push(at(&got, SIZE.0, 5, 1)[2]);
    }
    let (r8, r16) = (answers[0], answers[1]);
    assert_eq!(r8, 249, "U8 は描くたびに 8 ビットへ丸める");
    let (c, a) = (DEEP.a * (1.0 - FAINT.a), DEEP.a + FAINT.a * (1.0 - DEEP.a));
    let exact = (linear_to_srgb(c / a) * a * 255.0).round() as u8;
    assert!(r16.abs_diff(exact) <= 1, "F16: got={r16} exact={exact}");
    assert!(
        r16.abs_diff(r8) > 1,
        "F16={r16} が U8={r8} の丸めのつながりを避けていない"
    );
}

#[test]
fn not_composed_or_without_device_is_none() {
    let gpu = gpu();
    let fresh = blank(&gpu, SIZE);
    let composed = surface(&gpu, SIZE, &[(rect(0.0, 0.0, 8.0, 8.0), RED)]);
    let unready_child = blank(&gpu, (4, 4));
    let mut world = World::new();
    let fresh = world.spawn(fresh).id();
    let none = world.spawn_empty().id();
    let owner = world.spawn(composed).id();
    // 装置が無ければ、合成済みでも None。
    assert!(enqueue_surface_read(&world, owner).unwrap().is_none());
    world.insert_resource(gpu.core);
    assert!(enqueue_surface_read(&world, owner).unwrap().is_some());
    for entity in [fresh, none] {
        assert!(enqueue_surface_read(&world, entity).unwrap().is_none());
    }
    // 上げた子孫がまだ合成していなければ None。
    world.spawn((
        ChildOf(owner),
        unready_child,
        SurfacePlacement(PlacementKind::Auto {
            origin_px: (0, 0),
            size_px: (4, 4),
        }),
        AutoPromotion::in_phase(Phase::Active),
    ));
    assert!(enqueue_surface_read(&world, owner).unwrap().is_none());
}
