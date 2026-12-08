//! 両方の合成の色空間の入れ物の 3 つの読み（1 画素・全体・待たない全体）の一致・控え・白の倍率への無関係（WARP）。

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::bindings::{
    D2D_RECT_F, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_COLOR_F, D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT,
};
use crate::bindings::{DirectXAlphaMode, DirectXPixelFormat};
use crate::bindings::{ICompositionSurface, Size};
use crate::ecs::graphics::WucGraphicsResource;
use crate::ecs::graphics::color::SurfaceTone;
use windows_numerics::Matrix3x2;

const SIZE: (u32, u32) = (8, 8);

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

/// 合成の色空間 `mode` の入れ物に、半透明の赤の上に半透明の緑を重ねた 8×8 の描画面を持つ世界と持ち主。
fn scene(mode: ComposeMode) -> (World, Entity) {
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let core = GraphicsCore::new_warp().expect("GraphicsCore");
    let d2d = core.d2d_device().expect("d2d").get();
    let resource = WucGraphicsResource::new(d2d).expect("WUC");
    // SAFETY: Windows API 境界。有効な装置から DC を作り、命令の列を 1 本記録して閉じる。
    let (dc, list) = unsafe {
        let dc = d2d
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DC");
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        for (area, color) in [
            (
                rect(0.0, 0.0, 8.0, 8.0),
                D2D1_COLOR_F {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.5,
                },
            ),
            (
                rect(2.0, 1.0, 6.0, 5.0),
                D2D1_COLOR_F {
                    r: 0.0,
                    g: 1.0,
                    b: 0.0,
                    a: 0.6,
                },
            ),
        ] {
            let brush = dc.CreateSolidColorBrush(&color, None).unwrap();
            dc.FillRectangle(&area, &brush);
        }
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None::<&ID2D1Image>);
        list.Close().ok().unwrap();
        (dc, list)
    };
    let drawing = resource
        .graphics_device()
        .expect("graphics_device")
        .get()
        .CreateDrawingSurface(
            Size {
                width: SIZE.0 as f32,
                height: SIZE.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
        .expect("CreateDrawingSurface");
    let brush = resource
        .compositor()
        .expect("compositor")
        .get()
        .CreateSurfaceBrushWithSurface(&drawing.cast::<ICompositionSurface>().unwrap())
        .expect("brush");
    let mut sg = SurfaceGraphics::new(
        crate::com::shared::CompositionDrawingSurface::new(drawing),
        crate::com::shared::CompositionSurfaceBrush::new(brush),
        SIZE,
    );
    let mut comp = SurfaceComposite::new(&dc, SIZE).expect("入れ物");
    comp.set_tone(SurfaceTone {
        mode,
        white_scale: 1.0,
    })
    .expect("合成の色空間の入れ物");
    comp.compose(&dc, Matrix3x2::identity(), Some(&list), &[])
        .expect("合成");
    *sg.composite_slot() = Some(comp);
    let mut world = World::new();
    world.insert_resource(core);
    let owner = world.spawn(sg).id();
    (world, owner)
}

fn comp(world: &World, owner: Entity) -> &SurfaceComposite {
    world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .composite()
        .unwrap()
}

fn set_tone(world: &mut World, owner: Entity, tone: SurfaceTone) {
    world
        .get_mut::<SurfaceGraphics>(owner)
        .unwrap()
        .composite_slot()
        .as_mut()
        .unwrap()
        .set_tone(tone)
        .unwrap();
}

/// 3 つの読みを全画素で突き合わせ、全体の読みを返す。
fn three_reads(world: &World, owner: Entity) -> Vec<u8> {
    let comp = comp(world, owner);
    let core = world.resource::<GraphicsCore>();
    let all = comp.read_all(core.d2d_device().unwrap().get()).unwrap();
    let pending = enqueue_surface_read(world, owner)
        .expect("enqueue")
        .expect("積めない")
        .finish()
        .expect("finish");
    assert_eq!(all.len(), (SIZE.0 * SIZE.1 * 4) as usize);
    assert_eq!(pending, all, "待たない全体と全体");
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            let i = ((y * SIZE.0 + x) * 4) as usize;
            assert_eq!(all[i..i + 4], comp.read_pixel(x, y).unwrap(), "({x}, {y})");
        }
    }
    all
}

#[test]
fn three_reads_agree_on_every_pixel_in_both_compose_modes() {
    let (world, owner) = scene(ComposeMode::U8);
    let srgb = three_reads(&world, owner);
    // 半透明どうしの重なりが非自明な値を持つ（読みの経路の取り違えが値に出る）。
    assert!(srgb.chunks(4).any(|p| p[3] != 0 && p[3] != 255));
    let (world, owner) = scene(ComposeMode::F16);
    assert_ne!(three_reads(&world, owner), srgb, "混ぜる空間が読みに効く");
}

#[test]
fn second_read_of_same_pixel_and_generation_skips_the_gpu() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let (world, owner) = scene(mode);
        let comp = comp(&world, owner);
        let first = comp.read_pixel(3, 2).unwrap();
        let reads = comp.gpu_reads();
        assert_eq!(comp.read_pixel(3, 2).unwrap(), first, "{mode:?}");
        assert_eq!(comp.gpu_reads(), reads, "{mode:?}");
        comp.read_pixel(4, 2).unwrap();
        assert_eq!(comp.gpu_reads(), reads + 1, "{mode:?}");
    }
}

#[test]
fn u8_reads_return_the_container_bytes_as_is() {
    let (world, owner) = scene(ComposeMode::U8);
    let comp = comp(&world, owner);
    let device = world.resource::<GraphicsCore>().d2d_device().unwrap().get();
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    // SAFETY: Windows API 境界。新しい DC の写し先へ入れ物を写して読むだけ。`bits` は `pitch` 刻みの `h` 行。
    let raw = unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .unwrap();
        let staging = create_bitmap(
            &dc,
            SIZE,
            intermediate_format(ComposeMode::U8),
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        )
        .unwrap();
        staging
            .CopyFromBitmap(None, comp.bitmap(), None)
            .ok()
            .unwrap();
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging
            .Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
            .ok()
            .unwrap();
        let pitch = mapped.pitch as usize;
        let rows = std::slice::from_raw_parts(mapped.bits, (h - 1) * pitch + w * 4);
        let raw: Vec<u8> = (0..h)
            .flat_map(|y| rows[y * pitch..y * pitch + w * 4].iter().copied())
            .collect();
        staging.Unmap().ok().unwrap();
        raw
    };
    assert!(raw.chunks(4).any(|p| p[3] != 0 && p[3] != 255));
    assert_eq!(three_reads(&world, owner), raw);
}

#[test]
fn white_scale_does_not_change_any_read() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let (mut world, owner) = scene(mode);
        let base = three_reads(&world, owner);
        set_tone(
            &mut world,
            owner,
            SurfaceTone {
                mode,
                white_scale: 3.5,
            },
        );
        assert_eq!(three_reads(&world, owner), base, "{mode:?}");
    }
}
