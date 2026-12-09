//! 文字の区画・印・箱の描画面が WUC の木へ出ることを実のハードウェア GPU で確かめる。
//!
//! 本番の提示の道（[`TextLayerRuntime`] → `present_frame` → wintf の段）で描き、`Composition` の段も
//! 回してから、持ち主ごとに次を確かめる:
//!
//! - `VisualGraphics` が有効で、その見た目が窓の見た目の子として木に付いている。
//! - `SurfaceGraphics` が有効な WUC の描画面を持ち、見た目（`SpriteVisual`）の刷毛がその描画面の刷毛。
//! - WUC の描画面の画素（`ICompositionDrawingSurfaceInterop2::CopySurface` で読む・テストの確かめ方）が
//!   8 ビットへ戻すと入れ物の読み戻しと 1 段以内で、字か矢印の墨を持つ。

#[path = "support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use areka_emo_compose::{BoxLayout, EmoWorld, fold_boxes};
use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_emo_present::{EmoPresenter, TargetId};
use areka_emo_text::actor::{
    ResolvedBalloonText, SurfaceKeyResolver, SurfaceRef, TextLayerRuntime, TextSlotBinding,
};
use areka_emo_text::place::{PlaceKey, TextPlace};
use areka_emo_text::state::{SurfaceKeyOutcome, TextLayerConfig};
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::contract::{ActorKey, CueCommand, TimeSpan};
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::time::testing::ms;
use log_capture_kit::count_levels;
use support::bindings::{
    CompositionDrawingSurface, CompositionSurfaceBrush, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED,
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT, D2D1_PIXEL_FORMAT, ICompositionDrawingSurfaceInterop2,
    ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, IDXGISurface, SpriteVisual, Visual,
};
use support::{
    build_assets, cue, geometry_model, make_world_with_gpu, opaque_count, present_at,
    read_container, render_frame, show_surface, spawn_reserved_slot,
};
use windows_core::{IUnknown, Interface};
use wintf::ecs::color::{ComposeMode, SURFACE_FORMAT, rows_to_bgra8};
use wintf::ecs::world::Composition;
use wintf::ecs::{DPI, GraphicsCore, SurfaceGraphics, VisualGraphics};

/// 全部の字が見えている時刻。
const LATE: TimeSpan = ms(60_000);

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
fn read_wuc_surface(world: &World, owner: Entity) -> Vec<u8> {
    let graphics = world
        .get::<SurfaceGraphics>(owner)
        .expect("SurfaceGraphics");
    let surface = graphics
        .surface()
        .expect("WUC の描画面")
        .as_interface::<CompositionDrawingSurface>()
        .cast::<ICompositionDrawingSurfaceInterop2>()
        .expect("ICompositionDrawingSurfaceInterop2");
    let size = graphics.size;
    let device = world
        .resource::<GraphicsCore>()
        .d2d_device()
        .expect("d2d")
        .as_interface::<ID2D1Device>();
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は `pitch` 刻みの高さの行を指し、最後の行は少なくとも幅×8 バイト。
    unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let target = bitmap(&dc, size, D2D1_BITMAP_OPTIONS_TARGET);
        let mut dxgi: Option<IDXGISurface> = None;
        target.GetSurface(&mut dxgi).ok().expect("IDXGISurface");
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
        let mut mapped = D2D1_MAPPED_RECT::default();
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

/// wintf の描画の段の後に `Composition` の段を回す（`error!` は 0）。
fn render_and_compose(world: &mut World) {
    render_frame(world);
    let ((), counts) = count_levels(|| world.run_schedule(Composition));
    assert_eq!(counts.error, 0, "合成の段が error を残した");
}

/// 持ち主 `owner` の描画面が窓 `window` の見た目の下で WUC の木に出ていて、その画素が入れ物と一致する。
fn assert_on_wuc_tree(world: &World, window: Entity, owner: Entity, what: &str) {
    let host = world
        .get::<VisualGraphics>(window)
        .and_then(VisualGraphics::visual)
        .unwrap_or_else(|| panic!("{what}: 窓の見た目が無い"));
    let graphics = world
        .get::<VisualGraphics>(owner)
        .unwrap_or_else(|| panic!("{what}: VisualGraphics が無い"));
    assert!(graphics.is_valid(), "{what}: VisualGraphics が無効");
    let visual = graphics.visual().expect("見た目");
    assert_eq!(
        graphics.parent_visual(),
        Some(host),
        "{what}: 見た目が窓の見た目の子として木に付いていない"
    );

    let surface = world
        .get::<SurfaceGraphics>(owner)
        .unwrap_or_else(|| panic!("{what}: SurfaceGraphics が無い"));
    assert!(surface.is_valid(), "{what}: 描画面が無効");
    let brush = surface.brush().expect("描画面の刷毛");
    let shown = visual
        .as_interface::<Visual>()
        .cast::<SpriteVisual>()
        .expect("SpriteVisual")
        .Brush()
        .expect("見た目の刷毛");
    assert_eq!(
        shown.cast::<IUnknown>().unwrap(),
        brush
            .as_interface::<CompositionSurfaceBrush>()
            .cast::<IUnknown>()
            .unwrap(),
        "{what}: 見た目の刷毛が描画面の刷毛でない"
    );

    let (w, h) = surface.size;
    assert!(w > 0 && h > 0, "{what}: 描画面の大きさが 0");
    let wuc = read_wuc_surface(world, owner);
    let container = read_container(world, owner);
    assert_eq!(wuc.len(), (w * h * 4) as usize, "{what}: WUC の画素の長さ");
    let far = wuc
        .iter()
        .zip(&container)
        .position(|(w, c)| w.abs_diff(*c) > 1);
    assert!(
        far.is_none(),
        "{what}: WUC の描画面の画素が入れ物の読み戻しから 1 段より離れている（{far:?} バイト目）"
    );
    assert!(opaque_count(&wuc) > 0, "{what}: WUC の描画面に墨が無い");
}

/// 小さいバルーン（12px の字で 2〜3 行）。
const IMAGE: (u32, u32) = (120, 40);

/// 10×5 の不透明な矢印。
fn arrow() -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: 10,
        height: 5,
        bgra: [255u8; 4].repeat(10 * 5),
    })
}

/// あふれた台詞の区画と上の矢印の印の面は、どちらも窓の下の WUC の木へ出る。
#[test]
fn region_and_marker_surfaces_reach_the_wuc_tree_on_real_gpu() {
    let mut world = make_world_with_gpu();
    let (window, slot) = spawn_reserved_slot(&mut world);
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_balloon_markers(
        actor.clone(),
        MarkerPair {
            up: Some(arrow()),
            down: Some(arrow()),
        },
    );
    let model = geometry_model(
        (None, None),
        (None, None),
        (None, None, None, None),
        None,
        None,
    );
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        ResolvedBalloonText::resolve(&model, IMAGE),
    );
    for i in 0..8u32 {
        let at = ms(1000 * i);
        if i > 0 {
            rt.apply_cue(&cue("0", at, CueCommand::NewLine { ratio: 1.0 }, ms(0)));
        }
        rt.apply_cue(&cue(
            "0",
            at + ms(500),
            CueCommand::Text("あい".into()),
            ms(0),
        ));
    }
    present_at(&mut rt, &mut world, LATE).expect("提示");
    render_and_compose(&mut world);
    // 矢印は押し出された行の有無が変わった次の提示で出る。
    present_at(&mut rt, &mut world, LATE + ms(50)).expect("矢印の提示");
    render_and_compose(&mut world);

    let region = rt.surface(&actor).expect("区画").owner();
    assert_eq!(region, slot, "前提: 区画の持ち主は差し込み口");
    let marker = rt
        .marker_surface(&actor)
        .expect("前提: あふれて印の面が在る");
    assert_on_wuc_tree(&world, window, region, "区画");
    assert_on_wuc_tree(&world, window, marker.owner(), "印");
}

/// サーフェス 1000 は絵（element0）の上に箱 a（element1・(10,20)・80×40）を持つ。
const SHELL: &str = "\
balloon.a
{
size,80,40
}
surface1000
{
element0,overlay,p.png,0,0
element1,balloon,a,10,20
}
";

fn box_layout() -> BoxLayout {
    let world = EmoWorld::build(&parse(SHELL));
    let (layout, report) = fold_boxes(&parse_boxes(SHELL), &BTreeMap::new(), &world);
    assert_eq!(report.issues, vec![], "文面は誤りを持たない");
    layout
}

/// シェルの窓（拡大率 2）に箱を出すと、箱の面は窓の下の WUC の木へ出る。
#[test]
fn box_surface_reaches_the_wuc_tree_on_real_gpu() {
    let mut world = make_world_with_gpu();
    let window = world
        .spawn((DPI::from_dpi(192, 192), wintf::ecs::Window::default()))
        .id();
    let (emo_world, atlas) = build_assets(200, 120, vec![0x80; 200 * 120 * 4]);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), window, emo_world, atlas, 96);
    show_surface(&mut presenter, &mut world, TargetId(0));
    let view = presenter
        .text_slot_view(TargetId(0))
        .expect("表示確立後の text_slot_view");

    let layout = box_layout();
    let name = layout.placements(1000)[0].name.clone();
    let place = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(name),
    };
    let resolver: SurfaceKeyResolver = Box::new(|_, surface| match surface {
        SurfaceRef::Key(key) => key
            .parse()
            .map_or(SurfaceKeyOutcome::Unresolved, SurfaceKeyOutcome::Show),
        SurfaceRef::Id(id) => SurfaceKeyOutcome::Show(id),
    });
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_box_layout(&mut world, layout, resolver, vec![]);
    for command in [
        CueCommand::Emote { key: "1000".into() },
        CueCommand::BalloonSurface { key: "a".into() },
        CueCommand::Text("アヒル".into()),
    ] {
        rt.apply_cue(&cue("0", ms(0), command, ms(0)));
    }
    let shown = presenter
        .current_surface_id(TargetId(0))
        .expect("前提: 絵 1000 を表示している");
    rt.sync_boxes(&mut world, &[(ActorKey::from("0"), Some((view, shown)))]);
    present_at(&mut rt, &mut world, LATE).expect("提示");
    render_and_compose(&mut world);

    let surface = rt.surface_at(&place).expect("箱の面");
    assert_eq!(
        Some(surface.owner()),
        surface.window_child(),
        "前提: 箱の持ち主は窓の子"
    );
    assert_on_wuc_tree(&world, window, surface.owner(), "箱");
}
