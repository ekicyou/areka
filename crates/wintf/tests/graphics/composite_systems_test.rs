//! 入れ物（U8・F16）を通した描画面の実 GPU のテストと、差分の描き直しの範囲だけの道と全部の道の一致。
//!
//! 本物の登録（`EcsWorld` の `PreRenderSurface` と `RenderSurface`）を実の装置と WUC の資源で回す。
//! 窓は HWND の無い `Window` の部品だけ（画面に出さない）。WUC の描画面の画素は
//! `ICompositionDrawingSurfaceInterop2::CopySurface` で D2D のビットマップへ写して読む
//! （テストの確かめ方で、本番には使わない）。

use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use log_capture_kit::{CapturedEvent, capture, count_levels};
use std::mem::ManuallyDrop;
use windows_core::Interface;
use windows_numerics::Matrix3x2;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::color::{ComposeMode, SURFACE_FORMAT, rows_to_bgra8};
use wintf::ecs::layout::{Arrangement, GlobalArrangement, Offset, Size as LayoutSize};
use wintf::ecs::world::{EcsWorld, PreRenderSurface, RenderSurface};
use wintf::ecs::{
    ClipShape, ColorF, GraphicsCore, PixelRead, Rect, SurfaceGraphics, SurfaceGraphicsDirty,
    SurfaceImage, SurfaceReadback, Visual, VisualDrawContent, VisualTransform, Window,
    WucGraphicsResource,
};
use wintf::numerics::{Aabb, RectF};

use crate::bindings::{
    CompositionDrawingSurface, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_BLEND_MODE_MULTIPLY, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT, D2D1_PIXEL_FORMAT,
    ICompositionDrawingSurfaceInterop2, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext,
    IDXGISurface,
};

const SIZE: u32 = 32;

fn rect(l: f32, t: f32, r: f32, b: f32) -> RectF {
    RectF {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

/// `area` を `color` で塗る中身。`blend` なら混ぜ方は MULTIPLY、そうでなければ SOURCE_OVER。
fn filled(core: &GraphicsCore, area: RectF, color: ColorF, blend: bool) -> VisualDrawContent {
    let device = core.d2d_device().expect("d2d device");
    let dc = device
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("recording dc");
    let raw: &ID2D1DeviceContext = dc.as_interface();
    // SAFETY: Windows API 境界。記録用の DC で命令の列を 1 本記録して閉じる。
    let list = D2D1CommandList::new(unsafe { raw.CreateCommandList() }.expect("command list"));
    // SAFETY: 的は上で作った生きている命令の列。
    unsafe {
        raw.SetTarget(list.as_interface::<crate::bindings::ID2D1CommandList>());
        raw.BeginDraw();
    }
    let brush = dc.create_solid_color_brush(&color).expect("brush");
    dc.fill_rectangle(&area, &brush);
    // SAFETY: 上の BeginDraw と対になる。
    unsafe { raw.EndDraw(None, None) }.ok().expect("EndDraw");
    list.close().expect("close");
    if blend {
        VisualDrawContent::new_blend(
            Aabb(area),
            list,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_BLEND_MODE_MULTIPLY,
        )
    } else {
        VisualDrawContent::new(Aabb(area), list)
    }
}

fn color(r: f32, g: f32, b: f32) -> ColorF {
    ColorF { r, g, b, a: 1.0 }
}

/// 実の装置と WUC の資源を入れ、HWND の無い窓の下に 32x32 の持ち主と 3 つの節を置く。
/// 節は 赤の全面 → 不透明度 0.5 の青 (8,8)-(24,24) → MULTIPLY の黄 (12,12)-(20,20) の順。
fn setup() -> (EcsWorld, Entity) {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let core = GraphicsCore::new().expect("GraphicsCore");
    let wuc = WucGraphicsResource::new(
        core.d2d_device()
            .expect("d2d")
            .as_interface::<ID2D1Device>(),
    )
    .expect("WUC");
    let red = filled(
        &core,
        rect(0.0, 0.0, 32.0, 32.0),
        color(1.0, 0.0, 0.0),
        false,
    );
    let blue = filled(
        &core,
        rect(8.0, 8.0, 24.0, 24.0),
        color(0.0, 0.0, 1.0),
        false,
    );
    let yellow = filled(
        &core,
        rect(12.0, 12.0, 20.0, 20.0),
        color(1.0, 1.0, 0.0),
        true,
    );
    world.insert_resource(core);
    world.insert_resource(wuc);
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Visual::default(),
            Arrangement {
                size: LayoutSize {
                    width: SIZE as f32,
                    height: SIZE as f32,
                },
                ..Default::default()
            },
            ChildOf(window),
        ))
        .id();
    let mut half = Visual::default();
    half.set_opacity(0.5);
    world.spawn((Visual::default(), red, ChildOf(owner)));
    world.spawn((half, blue, ChildOf(owner)));
    world.spawn((Visual::default(), yellow, ChildOf(owner)));
    world.flush();
    // レイアウトは回さないので、描画面の大きさは配置の結果で与える
    *world.get_mut::<GlobalArrangement>(owner).unwrap() = GlobalArrangement {
        transform: Matrix3x2::identity(),
        bounds: Rect {
            left: 0.0,
            top: 0.0,
            right: SIZE as f32,
            bottom: SIZE as f32,
        },
    };
    (ecs, owner)
}

fn bitmap(
    dc: &ID2D1DeviceContext,
    (width, height): (u32, u32),
    options: D2D1_BITMAP_OPTIONS,
) -> ID2D1Bitmap1 {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: SURFACE_FORMAT.dxgi,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    };
    let size = D2D_SIZE_U { width, height };
    // SAFETY: Windows API 境界。初期の画素は渡さない。
    unsafe { dc.CreateBitmap(size, None, 0, &props) }.expect("CreateBitmap")
}

/// WUC の描画面（scRGB の f16）を D2D のビットマップへ写し、8 ビットのガンマの値へ直して行を幅×4 に詰めた
/// BGRA で返す（白の倍率 1.0 の描画面だけ）。
pub(crate) fn read_wuc_surface(world: &World, owner: Entity) -> Vec<u8> {
    let surface = world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .surface()
        .expect("WUC surface")
        .as_interface::<CompositionDrawingSurface>()
        .cast::<ICompositionDrawingSurfaceInterop2>()
        .expect("ICompositionDrawingSurfaceInterop2");
    let size = world.get::<SurfaceGraphics>(owner).unwrap().size;
    let device: &ID2D1Device = world
        .resource::<GraphicsCore>()
        .d2d_device()
        .expect("d2d")
        .as_interface();
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は `pitch` 刻みの高さの行を指し、最後の行は少なくとも幅×8 バイト。
    unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let target = bitmap(&dc, size, D2D1_BITMAP_OPTIONS_TARGET);
        let mut dxgi: Option<IDXGISurface> = None;
        target.GetSurface(&mut dxgi).ok().expect("GetSurface");
        let dxgi = dxgi.expect("IDXGISurface");
        surface
            .CopySurface(&dxgi, 0, 0, None)
            .ok()
            .expect("CopySurface");
        let staging = bitmap(
            &dc,
            size,
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        );
        staging
            .CopyFromBitmap(None, &target, None)
            .ok()
            .expect("CopyFromBitmap");
        let mut mapped = D2D1_MAPPED_RECT {
            pitch: 0,
            bits: core::ptr::null_mut(),
        };
        staging
            .Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
            .ok()
            .expect("Map");
        let len = (size.1 as usize).saturating_sub(1) * mapped.pitch as usize + size.0 as usize * 8;
        let rows = std::slice::from_raw_parts(mapped.bits, len);
        let bytes = rows_to_bgra8(rows, mapped.pitch, size, ComposeMode::F16);
        staging.Unmap().ok().expect("Unmap");
        bytes
    }
}

fn near(actual: [u8; 4], expected: [u8; 4]) -> bool {
    actual.iter().zip(expected).all(|(a, e)| a.abs_diff(e) <= 1)
}

/// ブレンドの節と不透明度 0.5 の節を含む木を描くと、`error!` が 0 で描き直しが続かず、
/// f16 で作られた WUC の描画面の画素を 8 ビットへ戻すと入れ物の画素と 1 段以内で、1 画素の読み戻しが答えの点の値を返す
#[test]
fn composite_reaches_wuc_surface_on_real_gpu() {
    crate::common::on_gpu_owner_thread(move || {
        let (mut ecs, owner) = setup();
        let ((), counts) = count_levels(|| {
            let world = ecs.world_mut();
            world.run_schedule(PreRenderSurface);
            world.run_schedule(RenderSurface);
        });
        assert_eq!(counts.error, 0, "描画の係が error を残した");
        let world = ecs.world_mut();
        assert_eq!(
            world.get::<SurfaceGraphics>(owner).unwrap().size,
            (SIZE, SIZE)
        );

        // 次の回に描き直しの印が立ち直らない（失敗の立て直しが続かない）
        world.increment_change_tick();
        let this_run = world.change_tick();
        let ((), counts) = count_levels(|| {
            world.run_schedule(PreRenderSurface);
            world.run_schedule(RenderSurface);
        });
        assert_eq!(counts.error, 0, "2 回目の描画が error を残した");
        let dirty = world
            .entity(owner)
            .get_change_ticks::<SurfaceGraphicsDirty>()
            .unwrap()
            .changed;
        assert!(dirty.get() < this_run.get(), "描き直しが続いている");

        let drawing = world
            .get::<SurfaceGraphics>(owner)
            .unwrap()
            .surface()
            .expect("WUC surface")
            .as_interface::<CompositionDrawingSurface>();
        assert_eq!(drawing.PixelFormat().unwrap().0, SURFACE_FORMAT.wuc);
        assert_eq!(drawing.AlphaMode().unwrap().0, SURFACE_FORMAT.alpha);
        let wuc = read_wuc_surface(world, owner);
        let (image, outer, half, blended) = world
            .run_system_once(move |readback: SurfaceReadback| {
                (
                    readback.read_all(owner),
                    readback.read_pixel(owner, 4, 4),
                    readback.read_pixel(owner, 10, 10),
                    readback.read_pixel(owner, 16, 16),
                )
            })
            .unwrap();
        let SurfaceImage::Pixels {
            width,
            height,
            bytes,
        } = image
        else {
            panic!("入れ物を読めない: {image:?}");
        };
        assert_eq!((width, height), (SIZE, SIZE));
        assert_near_all(&wuc, &bytes, width, "WUC の描画面と入れ物");

        // 赤だけ・赤に青 0.5・その上に黄の MULTIPLY（α 掛け済みの BGRA・±1）
        let expect = [
            (outer, [0, 0, 255, 255]),
            (half, [128, 0, 128, 255]),
            (blended, [0, 0, 128, 255]),
        ];
        for (read, expected) in expect {
            let PixelRead::Pixel(px) = read else {
                panic!("1 画素を読めない: {read:?}");
            };
            assert!(
                near(px, expected),
                "答えの点の値が違う: {px:?} 見本 {expected:?}"
            );
        }
        world.clear_entities();
    });
}

/// 描画面を広げて戻して広げる回ごとに、WUC の描画面と入れ物の読み戻しが今の大きさで 1 段以内で一致し、
/// 広げた所は透明、戻した回は初めの回とバイトで同じ
#[test]
fn resized_surface_shows_only_its_current_size_on_real_gpu() {
    crate::common::on_gpu_owner_thread(move || {
        let (mut ecs, owner) = setup();
        let world = ecs.world_mut();
        frame(world);
        let first = composite_bytes(world, owner);
        const WIDE: (u32, u32) = (48, 40);
        for (w, h) in [WIDE, (SIZE, SIZE), WIDE] {
            world.get_mut::<GlobalArrangement>(owner).unwrap().bounds = Rect {
                left: 0.0,
                top: 0.0,
                right: w as f32,
                bottom: h as f32,
            };
            frame(world);
            assert_eq!(world.get::<SurfaceGraphics>(owner).unwrap().size, (w, h));
            let wuc = read_wuc_surface(world, owner);
            let bytes = composite_bytes(world, owner);
            assert_near_all(&wuc, &bytes, w, "WUC の描画面と入れ物");
            let alpha = |x: u32, y: u32| bytes[(y * w + x) as usize * 4 + 3];
            if (w, h) == WIDE {
                assert_eq!(alpha(4, 4), 255, "赤の所");
                assert_eq!(alpha(40, 36), 0, "広げた所");
            } else {
                assert_same(&bytes, &first, w, "戻した回と初めの回");
            }
        }
        world.clear_entities();
    });
}

/// `F16` の入れ物を写した WUC の描画面を 8 ビットへ戻すと入れ物の読み戻しと 1 段以内で、
/// 赤に青 0.5 の画素は線形で混ぜた値になる
#[test]
fn f16_composite_reaches_wuc_surface_on_real_gpu() {
    crate::common::on_gpu_owner_thread(move || {
        let (mut ecs, owner) = setup();
        let world = ecs.world_mut();
        world.entity_mut(owner).insert(ComposeMode::F16);
        let ((), counts) = count_levels(|| {
            world.run_schedule(PreRenderSurface);
            world.run_schedule(RenderSurface);
        });
        assert_eq!(counts.error, 0, "描画の係が error を残した");
        let wuc = read_wuc_surface(world, owner);
        let (image, half) = world
            .run_system_once(move |readback: SurfaceReadback| {
                (readback.read_all(owner), readback.read_pixel(owner, 10, 10))
            })
            .unwrap();
        let SurfaceImage::Pixels { width, bytes, .. } = image else {
            panic!("入れ物を読めない: {image:?}");
        };
        assert_near_all(&wuc, &bytes, width, "F16 の WUC の描画面と入れ物");
        let PixelRead::Pixel(px) = half else {
            panic!("1 画素を読めない: {half:?}");
        };
        // 線形の 0.5 にガンマをかけた 188（ガンマの値で混ぜると 128）
        assert!(near(px, [188, 0, 188, 255]), "線形で混ぜていない: {px:?}");
        world.clear_entities();
    });
}

// ---- 差分の描き直しの実 GPU の確かめ ----

/// 範囲だけの道を通す持ち主の大きさ（DIP）。拡大 1.25 でもにじみの余白で全面にならない大きさ。
const SIDE: f32 = 40.0;

fn at(x: f32, y: f32, width: f32, height: f32) -> Arrangement {
    Arrangement {
        offset: Offset { x, y },
        size: LayoutSize { width, height },
        ..Default::default()
    }
}

/// `parent` の下に `(x, y)` の 8×8 の単色の件（混ぜ方 SOURCE_OVER・補間 LINEAR）。
fn item(world: &mut World, parent: Entity, x: f32, y: f32, c: ColorF) -> Entity {
    let content = filled(
        world.resource::<GraphicsCore>(),
        rect(0.0, 0.0, 8.0, 8.0),
        c,
        false,
    );
    world
        .spawn((
            Visual::default(),
            at(x, y, 8.0, 8.0),
            content,
            ChildOf(parent),
        ))
        .id()
}

/// 中身なしの節（変形を持つので節になる）。
fn group(world: &mut World, parent: Entity, visual: Visual, area: Arrangement) -> Entity {
    let parts = (visual, area, VisualTransform::default(), ChildOf(parent));
    world.spawn(parts).id()
}

/// 持ち主の下に木を組む（返した節が `Change` の `n`）。
type Build = fn(&mut World, Entity) -> Vec<Entity>;
/// 1 フレームの変え方。
type Change = fn(&mut World, &[Entity]);

/// 自分の窓の下に、`name` の SIDE 四方・拡大 `s` の持ち主を置き、`build` で木を組む（根の命令の列は
/// 持たない＝範囲だけの道に乗る）。窓を分けるのは、後から足す持ち主が先の持ち主の窓の子を
/// 変えないため。
fn owner(world: &mut World, name: &'static str, s: f32, build: Build) -> (Entity, Vec<Entity>) {
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Visual::default(),
            Name::new(name),
            at(0.0, 0.0, SIDE, SIDE),
            ChildOf(window),
        ))
        .id();
    let nodes = build(world, owner);
    world.flush();
    // レイアウトは回さないので、描画面の大きさと拡大は配置の結果で与える
    *world.get_mut::<GlobalArrangement>(owner).unwrap() = GlobalArrangement {
        transform: Matrix3x2 {
            m11: s,
            m12: 0.0,
            m21: 0.0,
            m22: s,
            m31: 0.0,
            m32: 0.0,
        },
        bounds: Rect {
            left: 0.0,
            top: 0.0,
            right: SIDE * s,
            bottom: SIDE * s,
        },
    };
    (owner, nodes)
}

/// 1 フレーム描き（`PreRenderSurface` と `RenderSurface`）、`error!` が 0 であることを確かめて記録を返す。
fn frame(world: &mut World) -> Vec<CapturedEvent> {
    world.increment_change_tick();
    let ((), events) = capture(|| {
        world.run_schedule(PreRenderSurface);
        world.run_schedule(RenderSurface);
    });
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert!(errors.is_empty(), "描画の係が error を残した: {errors:?}");
    events
}

/// `name` の描画面の、この回の描き直しの量の記録（1 行）。
fn damage<'a>(events: &'a [CapturedEvent], name: &str) -> &'a CapturedEvent {
    let mut lines = events
        .iter()
        .filter(|e| e.message() == "[render_surface] damage" && e.field("entity") == Some(name));
    let line = lines
        .next()
        .unwrap_or_else(|| panic!("{name} の描き直しの記録が無い"));
    assert!(lines.next().is_none(), "{name} の記録が 2 行ある");
    line
}

fn number(line: &CapturedEvent, field: &str) -> u64 {
    line.field(field)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("記録の欄 {field} が数でない: {line:?}"))
}

/// 入れ物の画素（行を幅×4 に詰めた BGRA）。
fn composite_bytes(world: &mut World, owner: Entity) -> Vec<u8> {
    let image = world
        .run_system_once(move |readback: SurfaceReadback| readback.read_all(owner))
        .unwrap();
    let SurfaceImage::Pixels { bytes, .. } = image else {
        panic!("入れ物を読めない: {image:?}");
    };
    bytes
}

/// 2 つの絵がバイトで同じ（違えば最初の画素の座標と値を出す）。
fn assert_same(got: &[u8], want: &[u8], width: u32, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: 大きさが違う");
    if let Some(i) = got.iter().zip(want).position(|(g, w)| g != w) {
        let px = i / 4;
        let (x, y) = (px % width as usize, px / width as usize);
        let at = px * 4;
        panic!(
            "{what}: ({x},{y}) が違う: {:?} 見本 {:?}",
            &got[at..at + 4],
            &want[at..at + 4]
        );
    }
}

/// 描画面（scRGB を 8 ビットへ戻した値）と入れ物の読み戻しが全部の画素で ±1（違えば最初の画素の座標と値を出す）。
fn assert_near_all(wuc: &[u8], composite: &[u8], width: u32, what: &str) {
    assert_eq!(wuc.len(), composite.len(), "{what}: 大きさが違う");
    let far = wuc
        .as_chunks::<4>()
        .0
        .iter()
        .zip(composite.as_chunks::<4>().0)
        .position(|(&w, &c)| !near(w, c));
    if let Some(px) = far {
        let (x, y) = (px % width as usize, px / width as usize);
        let at = px * 4;
        panic!(
            "{what}: ({x},{y}) が 1 段より離れている: {:?} 見本 {:?}",
            &wuc[at..at + 4],
            &composite[at..at + 4]
        );
    }
}

/// 同じ装置の描画面 2 枚で、範囲だけの道と初めから全部の道の答えをバイトで比べる。
///
/// 1. 持ち主 A を `build` の形で全部で描いて写す。
/// 2. A を `change` で変え、同じ回に B（`build` → `change` の形・作りたて）を足して描く。A は範囲だけの道
///    （`want_shift` なら平行移動の写しも）で、描画面へ写したのは全面より狭い範囲。B は全部。A と B の
///    入れ物と WUC の描画面の画素がバイトで一致する（A の写した範囲の外が前の写しのまま残らなければここで
///    違う）。A の WUC の描画面は A の入れ物と 1 段以内。A の画面は 1 の画面から変わっている。
/// 3. A に描き直しの印だけを立てて描く。何もしない回で、入れ物と描画面の画素は前のまま。
fn check_partial_matches_full(s: f32, build: Build, change: Change, want_shift: bool) {
    crate::common::on_gpu_owner_thread(move || {
        let mut ecs = EcsWorld::new();
        let world = ecs.world_mut();
        let core = GraphicsCore::new().expect("GraphicsCore");
        let wuc = WucGraphicsResource::new(
            core.d2d_device()
                .expect("d2d")
                .as_interface::<ID2D1Device>(),
        )
        .expect("WUC");
        world.insert_resource(core);
        world.insert_resource(wuc);

        let (a, a_nodes) = owner(world, "A", s, build);
        let events = frame(world);
        assert_eq!(damage(&events, "A").field_str("mode"), Some("full"));
        let width = world.get::<SurfaceGraphics>(a).unwrap().size.0;
        let before = read_wuc_surface(world, a);

        world.increment_change_tick();
        change(world, &a_nodes);
        let (b, b_nodes) = owner(world, "B", s, build);
        change(world, &b_nodes);
        let events = frame(world);
        let line = damage(&events, "A");
        assert_eq!(line.field_str("mode"), Some("partial"), "A: {line:?}");
        assert!(
            number(line, "present_area") < number(line, "surface_area"),
            "A は描画面の一部だけを写すはず: {line:?}"
        );
        assert_eq!(
            number(line, "shift_area") > 0,
            want_shift,
            "A の写しの有無: {line:?}"
        );
        assert_eq!(damage(&events, "B").field_str("mode"), Some("full"));
        let a_wuc = read_wuc_surface(world, a);
        let a_bytes = composite_bytes(world, a);
        assert_same(&a_bytes, &composite_bytes(world, b), width, "入れ物");
        assert_same(&a_wuc, &read_wuc_surface(world, b), width, "WUC の描画面");
        assert_near_all(&a_wuc, &a_bytes, width, "A の WUC の描画面と入れ物");
        assert!(a_wuc != before, "動かした節が画面に出ていない");

        world.increment_change_tick();
        world
            .get_mut::<SurfaceGraphicsDirty>(a)
            .unwrap()
            .set_changed();
        let events = frame(world);
        assert_eq!(damage(&events, "A").field_str("mode"), Some("skip"));
        assert_same(
            &composite_bytes(world, a),
            &a_bytes,
            width,
            "何もしない回の入れ物",
        );
        assert_same(
            &read_wuc_surface(world, a),
            &a_wuc,
            width,
            "何もしない回の WUC",
        );
        world.clear_entities();
    });
}

/// 同じ入れ物から WUC の描画面へ続けて写す回（全部・範囲だけ・色空間を替えた後・戻した後・広げた後）の
/// どれも、描画面が入れ物の読み戻しと 1 段以内。
#[test]
fn consecutive_copies_from_one_container_reach_wuc_surface_on_real_gpu() {
    crate::common::on_gpu_owner_thread(move || {
        let mut ecs = EcsWorld::new();
        let world = ecs.world_mut();
        let core = GraphicsCore::new().expect("GraphicsCore");
        let wuc = WucGraphicsResource::new(
            core.d2d_device()
                .expect("d2d")
                .as_interface::<ID2D1Device>(),
        )
        .expect("WUC");
        world.insert_resource(core);
        world.insert_resource(wuc);
        let (a, nodes) = owner(world, "A", 1.0, linear_items);
        let mut seen = Vec::new();
        let mut check = |world: &mut World, what: &str, mode: &str| {
            let events = frame(world);
            assert_eq!(damage(&events, "A").field_str("mode"), Some(mode), "{what}");
            let width = world.get::<SurfaceGraphics>(a).unwrap().size.0;
            let wuc = read_wuc_surface(world, a);
            assert_near_all(&wuc, &composite_bytes(world, a), width, what);
            assert!(wuc.iter().any(|&b| b != 0), "{what}: 描画面が空");
            seen.push(wuc);
        };
        check(world, "初めの回", "full");
        world.entity_mut(nodes[0]).insert(at(4.75, 2.25, 8.0, 8.0));
        check(world, "範囲だけの回", "partial");
        world.entity_mut(a).insert(ComposeMode::F16);
        check(world, "F16 へ替えた回", "full");
        world.entity_mut(a).insert(ComposeMode::U8);
        check(world, "U8 へ戻した回", "full");
        world.get_mut::<GlobalArrangement>(a).unwrap().bounds.right = SIDE + 8.0;
        check(world, "広げた回", "full");
        assert_ne!(seen[0], seen[1], "較正: 動かした節が画面に出る");
        assert_eq!(seen[1], seen[3], "U8 へ戻した回は替える前と同じ画面");
        world.clear_entities();
    });
}

/// LINEAR の赤 (3.5,3.5)・青 (15.25,4.5) と、離れた黄 (26,26)（写した範囲の外に残る絵）。返すのは [赤]。
fn linear_items(world: &mut World, root: Entity) -> Vec<Entity> {
    let red = item(world, root, 3.5, 3.5, color(1.0, 0.0, 0.0));
    item(world, root, 15.25, 4.5, color(0.0, 0.0, 1.0));
    item(world, root, 26.0, 26.0, color(1.0, 1.0, 0.0));
    vec![red]
}

/// 節を 1 つ（LINEAR の件を小数の位置へ）動かした回の画面が今の答えになり、描き直しの印だけの回は前のまま。
#[test]
fn moved_linear_item_at_fractional_position_partial_matches_full_on_real_gpu() {
    for s in [1.0, 1.25] {
        check_partial_matches_full(
            s,
            linear_items,
            |w, n| {
                w.entity_mut(n[0]).insert(at(4.75, 2.25, 8.0, 8.0));
            },
            false,
        );
    }
}

/// 不透明度 0.5 の層の組 (2,2)-(34,12) の中の赤（左端）と青（右端）・離れた黄 (26,26)。返すのは [青]。
/// 青を動かすと描く矩形は青の周りだけで、層は描く矩形の縁をまたぐ。
fn layer_across_rect(world: &mut World, root: Entity) -> Vec<Entity> {
    let mut half = Visual::default();
    half.set_opacity(0.5);
    let layer = group(world, root, half, at(2.0, 2.0, 32.0, 10.0));
    item(world, layer, 0.0, 0.0, color(1.0, 0.0, 0.0));
    let blue = item(world, layer, 22.0, 0.0, color(0.0, 0.0, 1.0));
    item(world, root, 26.0, 26.0, color(1.0, 1.0, 0.0));
    vec![blue]
}

#[test]
fn opacity_layer_across_draw_rect_edge_partial_matches_full_on_real_gpu() {
    for s in [1.0, 1.25] {
        check_partial_matches_full(
            s,
            layer_across_rect,
            |w, n| {
                w.entity_mut(n[0]).insert(at(23.0, 1.0, 8.0, 8.0));
            },
            false,
        );
    }
}

/// 根の下の矩形の切り抜き (8,8)-(32,32) の中に動かす中身（24×40）。中身には赤 (2,2)・小数の位置の青・
/// 下の外の緑（入る）・上へはみ出す黄（出る）。WARP で上へ 4 の写しが効く形（余白込みで件の範囲が
/// 重ならない・規則 (1) が帯を写しの先へ広げない）。返すのは [中身]。
fn scroll_box(world: &mut World, root: Entity) -> Vec<Entity> {
    let clip = Visual {
        clip: Some(ClipShape::Rectangle),
        ..Default::default()
    };
    let clip = group(world, root, clip, at(8.0, 8.0, 24.0, 24.0));
    let content = group(world, clip, Visual::default(), at(0.0, 0.0, 24.0, 40.0));
    item(world, content, 2.0, 2.0, color(1.0, 0.0, 0.0));
    item(world, content, 13.5, 11.25, color(0.0, 0.0, 1.0));
    item(world, content, 2.0, 27.0, color(0.0, 1.0, 0.0));
    item(world, content, 14.0, -6.5, color(1.0, 1.0, 0.0));
    vec![content]
}

/// 拡大 1.25 で中身を上へ 4 DIP（5 px の整数）動かすと平行移動の写しを使い、全部の答えとバイトで一致する。
#[test]
fn integer_shift_copy_at_scale_1_25_matches_full_on_real_gpu() {
    check_partial_matches_full(
        1.25,
        scroll_box,
        |w, n| {
            w.entity_mut(n[0]).insert(at(0.0, -4.0, 24.0, 40.0));
        },
        true,
    );
}
