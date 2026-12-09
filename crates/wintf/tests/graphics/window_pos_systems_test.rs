//! `src/ecs/graphics/systems/window_pos.rs` 系システムのテスト
//!
//! - invalidate_dependent_components: 装置が無効なとき窓・見た目・描画面・画像・WUC を
//!   全部倒し、命令の列を外すこと。装置の資源が無いときの no-op 経路。
//! - apply_window_pos_changes: 積んだ SetWindowPosCommand を `drain_window_pos_commands()` で
//!   取り出し、飛ばす・積む・対象外の 3 つの分岐を確かめる。キューはスレッドごとなので、
//!   GPU の持ち主のスレッドでは包まない（包むと共有のスレッドに指令が残る）。

use bevy_ecs::prelude::*;
use std::ptr::null_mut;

use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1Geometry};
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::{
    BitmapSourceGraphics, GraphicsCore, Point, SizeI, Window, WindowHandle, WindowPos,
    apply_window_pos_changes, invalidate_dependent_components,
};

use crate::bindings::{
    CW_USEDEFAULT, D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_PROPERTIES1, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_PIXEL_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, ID2D1DeviceContext, ID2D1Factory, ID2D1Geometry,
};

fn run_invalidate(world: &mut World) {
    let mut schedule = Schedule::default();
    schedule.add_systems(invalidate_dependent_components);
    schedule.run(world);
}

fn run_apply_window_pos(world: &mut World) {
    let mut schedule = Schedule::default();
    // 指令のキューはスレッドごと。テストのスレッドで回して、同じスレッドで取り出す。
    schedule.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
    schedule.add_systems(apply_window_pos_changes);
    schedule.run(world);
}

/// テスト用の実 ID2D1Bitmap1 を作成する（CPU 読み出し不可・描画不可の最小構成）
fn create_test_bitmap(graphics: &GraphicsCore) -> D2D1Bitmap1 {
    let dc: &ID2D1DeviceContext = graphics
        .device_context()
        .expect("device context")
        .as_interface();
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    let size = D2D_SIZE_U {
        width: 2,
        height: 2,
    };
    // SAFETY: 初期の画素は渡さず、性質は生きている局所変数。
    D2D1Bitmap1::new(unsafe { dc.CreateBitmap(size, None, 0, &props) }.expect("test bitmap"))
}

// ========================================================================
// invalidate_dependent_components
// ========================================================================

/// GraphicsCore 無効時に BitmapSourceGraphics が無効化される
#[test]
fn invalidate_invalidates_bitmap_source_when_graphics_invalid() {
    let mut graphics = GraphicsCore::new().expect("GraphicsCore creation");
    let bitmap = create_test_bitmap(&graphics);

    let mut bsg = BitmapSourceGraphics::new();
    bsg.set_bitmap(bitmap);
    assert!(bsg.is_valid());

    graphics.invalidate();

    let mut world = World::new();
    world.insert_resource(graphics);
    let entity = world.spawn(bsg).id();

    run_invalidate(&mut world);

    let bsg = world.get::<BitmapSourceGraphics>(entity).unwrap();
    assert!(
        !bsg.is_valid(),
        "bitmap source should be invalidated when GraphicsCore is invalid"
    );
}

/// 無効化の確かめに使う数（見た目の部品に変化の印が立った数）
#[derive(Resource, Default)]
struct ChangedVisuals(usize);

fn count_changed_visuals(
    query: Query<(), Changed<wintf::ecs::VisualGraphics>>,
    mut counter: ResMut<ChangedVisuals>,
) {
    counter.0 = query.iter().count();
}

/// GraphicsCore 無効時に窓・見た目・描画面・画像・WUC が全部無効になり、命令の列が外れる。
/// 倒れた部品には二度と可変で触らない（2 回目の無効化で見た目の変化の印が立たない）。
#[test]
fn invalidate_invalidates_all_and_removes_command_lists() {
    crate::common::on_gpu_owner_thread(move || {
        use crate::bindings::{
            CompositionGraphicsDevice, Compositor, CreateWindowExW, DestroyWindow,
            DirectXAlphaMode, DirectXPixelFormat, ICompositionSurface, Size, Visual, WS_POPUP,
        };
        use windows_core::{Interface, w};
        use wintf::com::shared;
        use wintf::ecs::world::FrameCount;
        use wintf::ecs::{
            GraphicsCommandList, HasGraphicsResources, SurfaceGraphics, VisualGraphics,
            WindowGraphics, WucGraphicsResource, init_window_graphics, init_wuc_resource,
        };

        // 表示しない最上位の窓（WindowGraphics は実の HWND が要る）
        // SAFETY: 組み込みの窓の種類と静的な文字列で作り、親・メニュー・インスタンス・引数は null。
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                WS_POPUP,
                0,
                0,
                8,
                8,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null(), "hidden window");

        let mut world = World::new();
        world.insert_resource(GraphicsCore::new().expect("GraphicsCore creation"));
        world.insert_resource(FrameCount(1));
        let window = world
            .spawn((
                Window::default(),
                WindowHandle::from_raw(hwnd.cast()),
                HasGraphicsResources,
            ))
            .id();
        let mut setup = Schedule::default();
        setup.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
        setup.add_systems((init_wuc_resource, init_window_graphics).chain());
        setup.run(&mut world);
        assert!(world.get::<WindowGraphics>(window).unwrap().is_valid());

        let wuc_resource = world.resource::<WucGraphicsResource>();
        let compositor = wuc_resource
            .compositor()
            .expect("compositor")
            .as_interface::<Compositor>()
            .clone();
        let gd = wuc_resource
            .graphics_device()
            .expect("graphics_device")
            .as_interface::<CompositionGraphicsDevice>()
            .clone();
        let visual: Visual = compositor
            .CreateSpriteVisual()
            .expect("visual")
            .cast()
            .expect("cast to Visual");
        let surface = gd
            .CreateDrawingSurface(
                Size {
                    width: 4.0,
                    height: 4.0,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )
            .expect("surface");
        let brush = compositor
            .CreateSurfaceBrushWithSurface(&surface.cast::<ICompositionSurface>().unwrap())
            .expect("brush");
        let mut bsg = BitmapSourceGraphics::new();
        bsg.set_bitmap(create_test_bitmap(world.resource::<GraphicsCore>()));
        let entity = world
            .spawn((
                VisualGraphics::new(shared::Visual::new(visual)),
                SurfaceGraphics::new(
                    shared::CompositionDrawingSurface::new(surface),
                    shared::CompositionSurfaceBrush::new(brush),
                    (4, 4),
                ),
                bsg,
                GraphicsCommandList::empty(),
            ))
            .id();

        world.resource_mut::<GraphicsCore>().invalidate();
        world.init_resource::<ChangedVisuals>();
        let mut schedule = Schedule::default();
        schedule.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
        schedule.add_systems((invalidate_dependent_components, count_changed_visuals).chain());
        schedule.run(&mut world);

        assert!(!world.resource::<WucGraphicsResource>().is_valid());
        assert!(!world.get::<WindowGraphics>(window).unwrap().is_valid());
        assert!(!world.get::<VisualGraphics>(entity).unwrap().is_valid());
        assert!(!world.get::<SurfaceGraphics>(entity).unwrap().is_valid());
        assert!(
            !world
                .get::<BitmapSourceGraphics>(entity)
                .unwrap()
                .is_valid()
        );
        assert!(
            world.get::<GraphicsCommandList>(entity).is_none(),
            "command lists belong to the old device and must be removed"
        );

        schedule.run(&mut world);
        assert_eq!(
            world.resource::<ChangedVisuals>().0,
            0,
            "already-invalid parts must not be touched mutably again"
        );

        world.clear_entities();
        // SAFETY: 上で作った窓を 1 回だけ壊す。
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    });
}

/// 装置の失いで木の資源が倒れる: 節の描く中身が外れ（節のまま）、根の列が空になり、
/// 任意の図形の切り抜きが「切り抜きなし」へ戻る。
#[test]
fn invalidate_drops_draw_tree_resources() {
    use wintf::ecs::{ClipShape, DrawCommand, DrawTree, Visual, VisualDrawContent, WorldVisual};

    let graphics = GraphicsCore::new().expect("GraphicsCore creation");
    // SAFETY: 矩形は呼び出しの間生きている一時の値。
    let geometry = unsafe {
        graphics
            .d2d_factory()
            .expect("factory")
            .as_interface::<ID2D1Factory>()
            .CreateRectangleGeometry(&D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: 4.0,
                bottom: 4.0,
            })
    }
    .expect("geometry");
    let dc: &ID2D1DeviceContext = graphics
        .device_context()
        .expect("device context")
        .as_interface();
    // SAFETY: `dc` は生きているデバイスコンテキスト。
    let command_list =
        D2D1CommandList::new(unsafe { dc.CreateCommandList() }.expect("command list"));
    command_list.close().expect("close");

    let mut tree = DrawTree::default();
    tree.commands.push(DrawCommand::PopClipRect);
    let mut world = World::new();
    world.insert_resource(graphics);
    let root = world
        .spawn((
            Visual {
                clip: Some(ClipShape::Geometry(D2D1Geometry::new::<ID2D1Geometry>(
                    geometry.into(),
                ))),
                ..Default::default()
            },
            tree,
        ))
        .id();
    let node = world
        .spawn((
            Visual::default(),
            VisualDrawContent::new_ex(
                wintf::numerics::Aabb(wintf::numerics::RectF::default()),
                command_list,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            ),
        ))
        .id();

    world.resource_mut::<GraphicsCore>().invalidate();
    run_invalidate(&mut world);

    assert!(world.get::<VisualDrawContent>(node).is_none());
    assert!(
        world.get::<WorldVisual>(node).is_some(),
        "中身を外しても節のまま"
    );
    assert!(world.get::<DrawTree>(root).unwrap().commands.is_empty());
    assert_eq!(world.get::<Visual>(root).unwrap().clip, None);
}

/// GraphicsCore リソース不在時は早期リターン（Option<Res> = None 経路）
#[test]
fn invalidate_noop_without_graphics_resource() {
    let graphics = GraphicsCore::new().expect("GraphicsCore creation");
    let bitmap = create_test_bitmap(&graphics);
    let mut bsg = BitmapSourceGraphics::new();
    bsg.set_bitmap(bitmap);
    assert!(bsg.is_valid());
    drop(graphics); // リソースとして挿入しない

    let mut world = World::new();
    let entity = world.spawn(bsg).id();

    run_invalidate(&mut world);

    let bsg = world.get::<BitmapSourceGraphics>(entity).unwrap();
    assert!(
        bsg.is_valid(),
        "missing GraphicsCore resource must be a no-op"
    );
}

// ========================================================================
// apply_window_pos_changes（積んだ指令を drain_window_pos_commands で取り出して確かめる）
// ========================================================================

/// CW_USEDEFAULT の WindowPos は飛ばす（指令を積まない）
#[test]
fn apply_window_pos_skips_cw_usedefault() {
    let mut world = World::new();
    world.spawn((
        Window::default(),
        WindowHandle::from_raw(null_mut()),
        WindowPos {
            position: Some(Point {
                x: CW_USEDEFAULT,
                y: 0,
            }),
            size: None,
            ..Default::default()
        },
    ));

    run_apply_window_pos(&mut world);

    assert!(
        drain_window_pos_commands().is_empty(),
        "CW_USEDEFAULT must not enqueue a SetWindowPos command"
    );
}

/// 無効な HWND では座標の変換が失敗し、元の座標のまま 1 件積む
#[test]
fn apply_window_pos_fallback_on_invalid_hwnd() {
    let mut world = World::new();
    world.spawn((
        Window::default(),
        WindowHandle::from_raw(null_mut()),
        WindowPos {
            position: Some(Point { x: 10, y: 20 }),
            size: Some(SizeI {
                width: 100,
                height: 50,
            }),
            ..Default::default()
        },
    ));

    run_apply_window_pos(&mut world);

    let commands = drain_window_pos_commands();
    assert_eq!(commands.len(), 1, "exactly one command must be enqueued");
    let cmd = &commands[0];
    assert_eq!(cmd.hwnd.as_raw(), null_mut());
    assert_eq!(
        (cmd.x, cmd.y, cmd.width, cmd.height),
        (10, 20, 100, 50),
        "fallback must keep the original client coordinates"
    );
}

/// Window を持たないエンティティは With<Window> で対象外（指令を積まない）
#[test]
fn apply_window_pos_ignores_non_window_entities() {
    let mut world = World::new();
    world.spawn((
        WindowHandle::from_raw(null_mut()),
        WindowPos {
            position: Some(Point { x: 1, y: 2 }),
            size: None,
            ..Default::default()
        },
    ));

    run_apply_window_pos(&mut world);

    assert!(
        drain_window_pos_commands().is_empty(),
        "entities without Window must not enqueue a command"
    );
}
