//! WARP の足場: 画面に出さずに木を絵へ描き、CPU へ読み戻す。
//! 環境変数の門なしで普通のテストとして走る。画素の答えに限って WARP を使う（実 GPU のテストは別に残す）。
//!
//! 工場と装置はプロセスで 1 度だけ作り、テストごとに作るのは DC と的のビットマップだけ。
//! 節の描く中身はこの装置の DC で記録すること（命令の列は装置に結びつく・
//! `draw_content_test_support::solid_rect_content` の WIC の中身は使えない）。

use super::super::*;
use super::builder::*;
use super::command::DrawCommand;
use super::emit::emit;
use crate::bindings::D3D_DRIVER_TYPE_WARP;
use crate::bindings::DXGI_FORMAT_B8G8R8A8_UNORM;
use crate::bindings::IDXGIDevice;
use crate::bindings::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT, D2D1_PIXEL_FORMAT, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION, ID2D1Bitmap1, ID2D1CommandList, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory, ID2D1Factory1, ID2D1Geometry, ID2D1SolidColorBrush,
};
use crate::com::d3d11::d3d11_create_device;
use crate::com::shared::D2D1CommandList;
use crate::ecs::graphics::color::{
    ComposeMode, intermediate_format, pixel_bytes, prepare_dc, rows_to_bgra8,
};
use crate::ecs::window::ModuleHandle;
use crate::numerics::{Aabb, from_rect_f};
use bevy_ecs::system::SystemState;
use std::mem::ManuallyDrop;
use std::sync::OnceLock;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

/// WARP の D2D の装置（プロセスで 1 つ）。入れ物や読み戻しのテストが自分で DC を作るときに使う。
pub(crate) fn warp_device() -> &'static ID2D1Device {
    static DEVICE: OnceLock<crate::ecs::WarpDevice> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            crate::ecs::WarpDevice(crate::ecs::warp_d2d_device().expect("WARP の D2D の装置"))
        })
        .0
        .get()
}

/// `warp_device` とは別の D2D の装置の DC（同じ工場・96 DPI）。装置をまたぐ資源の確かめに使う。
pub(crate) fn other_device_dc() -> ID2D1DeviceContext {
    let d3d = d3d11_create_device(
        D3D_DRIVER_TYPE_WARP,
        ModuleHandle::from_raw(std::ptr::null_mut()),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION as u32,
        None,
        None,
    )
    .expect("WARP の D3D11 装置");
    let dxgi: IDXGIDevice = d3d.get().cast().expect("IDXGIDevice");
    // SAFETY: Windows API 境界。工場は MULTI_THREADED。
    unsafe {
        let factory: ID2D1Factory1 = warp_factory().cast().unwrap();
        let device = factory.CreateDevice(&dxgi).expect("D2D の装置");
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DC");
        dc.SetDpi(96.0, 96.0);
        dc
    }
}

/// WARP の装置の新しい DC（96 DPI）。
pub(crate) fn warp_dc() -> ID2D1DeviceContext {
    let dc =
        unsafe { warp_device().CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.expect("DC");
    unsafe { dc.SetDpi(96.0, 96.0) };
    dc
}

/// 装置と同じ工場（切り抜きの図形はこれで作る・別の工場の図形は D2DERR_WRONG_FACTORY）。
pub(crate) fn warp_factory() -> ID2D1Factory {
    let mut factory = None;
    // SAFETY: Windows API 境界。生きている装置から工場を取るだけ。
    unsafe { warp_device().GetFactory(&mut factory) };
    factory.expect("工場")
}

/// BGRA（premultiplied）。
pub(crate) const RED: [u8; 4] = [0, 0, 255, 255];
pub(crate) const BLUE: [u8; 4] = [255, 0, 0, 255];
pub(crate) const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// 単色の矩形を 1 つ塗った描く中身（WARP の装置で記録）。`bgra` は不透明の色。
pub(crate) fn solid(rect: D2D_RECT_F, bgra: [u8; 4]) -> VisualDrawContent {
    solid_on(&warp_dc(), rect, bgra)
}

/// [`solid`] を `dc` の装置で記録した中身（その装置で描く木に置く）。
pub(crate) fn solid_on(
    dc: &ID2D1DeviceContext,
    rect: D2D_RECT_F,
    bgra: [u8; 4],
) -> VisualDrawContent {
    fill(dc, rect, bgra, |dc, brush| unsafe {
        dc.FillRectangle(&rect, brush)
    })
}

/// (0, 0)-(w, h) に内接する楕円を 1 つ塗った描く中身（縁は被覆でにじむ）。
pub(crate) fn solid_ellipse(w: f32, h: f32, bgra: [u8; 4]) -> VisualDrawContent {
    let e = D2D1_ELLIPSE {
        point: windows_numerics::Vector2 {
            x: w / 2.0,
            y: h / 2.0,
        },
        radiusX: w / 2.0,
        radiusY: h / 2.0,
    };
    fill(&warp_dc(), rect(0.0, 0.0, w, h), bgra, |dc, brush| unsafe {
        dc.FillEllipse(&e, brush)
    })
}

/// 不透明の色 `bgra` の筆で `paint` を記録した、範囲 `bounds` の描く中身。
fn fill(
    dc: &ID2D1DeviceContext,
    bounds: D2D_RECT_F,
    bgra: [u8; 4],
    paint: impl FnOnce(&ID2D1DeviceContext, &ID2D1SolidColorBrush),
) -> VisualDrawContent {
    let color = D2D1_COLOR_F {
        r: bgra[2] as f32 / 255.0,
        g: bgra[1] as f32 / 255.0,
        b: bgra[0] as f32 / 255.0,
        a: bgra[3] as f32 / 255.0,
    };
    unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        let brush = dc.CreateSolidColorBrush(&color, None).unwrap();
        paint(dc, &brush);
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        list.Close().unwrap();
        VisualDrawContent::new(
            Aabb::new_rect(from_rect_f(bounds)),
            D2D1CommandList::new(list),
        )
    }
}

/// 親の中の `(x, y)` に `w`×`h` の配置。
pub(crate) fn at(x: f32, y: f32, w: f32, h: f32) -> crate::ecs::layout::Arrangement {
    crate::ecs::layout::Arrangement {
        offset: crate::ecs::Offset { x, y },
        size: crate::ecs::Size {
            width: w,
            height: h,
        },
        ..Default::default()
    }
}

pub(crate) fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

pub(crate) fn px(left: i32, top: i32, right: i32, bottom: i32) -> PxRect {
    PxRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 市松の `side`×`side` の絵を 8×8 の矩形へ `DrawBitmap` で描く中身（補間が絵の縁の外ににじみうる・
/// `side` が 8 より大きければ中身の中で縮める）。
pub(crate) fn checker(
    bgra: [u8; 4],
    mode: D2D1_INTERPOLATION_MODE,
    side: u32,
) -> VisualDrawContent {
    let dc = warp_dc();
    let data: Vec<u8> = (0..side * side)
        .flat_map(|i| {
            if (i % side + i / side).is_multiple_of(2) {
                bgra
            } else {
                CLEAR
            }
        })
        .collect();
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: ManuallyDrop::new(None),
    };
    unsafe {
        let bitmap = dc
            .CreateBitmap(
                D2D_SIZE_U {
                    width: side,
                    height: side,
                },
                Some(data.as_ptr() as *const _),
                side * 4,
                &props,
            )
            .unwrap();
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        let dest = rect(0.0, 0.0, 8.0, 8.0);
        dc.DrawBitmap(&bitmap, Some(&dest), 1.0, mode, None, None);
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        list.Close().unwrap();
        VisualDrawContent {
            interpolation_mode: mode,
            ..VisualDrawContent::new(Aabb::new(0.0, 0.0, 8.0, 8.0), D2D1CommandList::new(list))
        }
    }
}

/// 市松の絵の件 A・B（同じ変形 `t`・補間 `mode`・絵の大きさ `side`・B は A の動く範囲にかかる）と、
/// B の上の小さい件。返すのは [A, B, 小さい件]。
pub(crate) fn checker_pair(
    w: &mut World,
    root: Entity,
    t: crate::numerics::Transform2D,
    mode: D2D1_INTERPOLATION_MODE,
    side: u32,
) -> Vec<Entity> {
    let mut spawn = |x, y, c: VisualDrawContent| {
        let parts = (Visual::default(), at(x, y, 8.0, 8.0), c, ChildOf(root));
        w.spawn((parts, VisualTransform(t))).id()
    };
    let a = spawn(4.5, 4.25, checker(RED, mode, side));
    let b = spawn(15.0, 13.0, checker(BLUE, mode, side));
    let small = (
        at(18.0, 16.0, 3.0, 3.0),
        solid(rect(0.0, 0.0, 3.0, 3.0), RED),
    );
    vec![
        a,
        b,
        w.spawn((Visual::default(), small, ChildOf(root))).id(),
    ]
}

/// 読み戻した絵（行を詰めた BGRA）。
pub(crate) struct Pixels {
    pub width: u32,
    pub bytes: Vec<u8>,
}

impl Pixels {
    pub(crate) fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        self.bytes[i..i + 4].try_into().unwrap()
    }
}

/// `(x, y)` の画素が `expected` と 1 チャネル ±1 で一致するか（外れたら座標と値つきで panic）。
pub(crate) fn pixel_near(actual: &Pixels, expected: [u8; 4], x: u32, y: u32) {
    let got = actual.at(x, y);
    let near = got
        .iter()
        .zip(expected)
        .all(|(&a, e)| (a as i16 - e as i16).abs() <= 1);
    assert!(near, "({x}, {y}): got {got:?}, expected {expected:?}");
}

fn make_bitmap(
    dc: &ID2D1DeviceContext,
    w: u32,
    h: u32,
    options: D2D1_BITMAP_OPTIONS,
    data: Option<&Pixels>,
) -> ID2D1Bitmap1 {
    make_bitmap_as(dc, w, h, options, data, DXGI_FORMAT_B8G8R8A8_UNORM)
}

pub(crate) fn make_bitmap_as(
    dc: &ID2D1DeviceContext,
    w: u32,
    h: u32,
    options: D2D1_BITMAP_OPTIONS,
    data: Option<&Pixels>,
    format: crate::bindings::DXGI_FORMAT,
) -> ID2D1Bitmap1 {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    };
    unsafe {
        dc.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            data.map(|p| p.bytes.as_ptr() as *const _),
            data.map_or(0, |p| p.width * 4),
            &props,
        )
    }
    .expect("ビットマップ")
}

/// 根 `root` の下の木を本番と同じ順（`fill_world_visuals`→`build`→`emit`）で `w×h` の透明な
/// 的へ描き、読み戻す。viewport は本番と同じく根の `Arrangement.size` の矩形
/// （大きさ 0 の根は全部間引かれる）。`root_transform` は DIP→物理。
pub(crate) fn render_tree_to_pixels(
    world: &mut World,
    root: Entity,
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
) -> Pixels {
    let image =
        crate::ecs::render_tree_offscreen(warp_device(), world, root, (w, h), root_transform)
            .expect("画面の外へ描く");
    Pixels {
        width: image.width,
        bytes: image.bytes,
    }
}

/// 根 `root` の下の木を組んだ描く列。`viewport` が `None` なら本番と同じ根の `Arrangement.size`。
/// 呼ぶたびに変化の覚えを新しくするので、全部の節の版が上がる（続くフレームは [`TreeFrames`]）。
pub(crate) fn tree_commands(
    world: &mut World,
    root: Entity,
    viewport: Option<Aabb>,
) -> Vec<DrawCommand> {
    TreeFrames::new(world).commands(world, root, viewport)
}

/// 続くフレームの描く列を組む。変化の覚えを持ち続けるので、変えない節の版は上がらない（本番の係と同じ）。
pub(crate) struct TreeFrames(SystemState<Query<'static, 'static, FillData>>);

impl TreeFrames {
    pub(crate) fn new(world: &mut World) -> Self {
        Self(SystemState::new(world))
    }

    /// [`tree_commands`] と同じ列（この覚えの前の呼び出しからの変化だけ版を上げる）。
    pub(crate) fn commands(
        &mut self,
        world: &mut World,
        root: Entity,
        viewport: Option<Aabb>,
    ) -> Vec<DrawCommand> {
        build_commands(world, root, viewport, &mut self.0)
    }
}

fn build_commands(
    world: &mut World,
    root: Entity,
    viewport: Option<Aabb>,
    fill_state: &mut SystemState<Query<FillData>>,
) -> Vec<DrawCommand> {
    let scan = scan_with(world, root, fill_state);
    let visited: Vec<_> = scan.visible_nodes().collect();

    let viewport = viewport.unwrap_or_else(|| {
        let size = world
            .get::<crate::ecs::layout::Arrangement>(root)
            .map(|a| a.size)
            .unwrap_or_default();
        Aabb::new(0.0, 0.0, size.width, size.height)
    });
    let frame = TreeFrame::Root {
        root,
        root_name: None,
    };
    frame_commands(world, &frame, viewport, &visited)
}

/// 根 `root` の下を埋める係の 1 度の歩きで記した走査の列（変化の覚えは新しい）。
pub(crate) fn tree_scan(world: &mut World, root: Entity) -> TreeScan {
    let mut state = SystemState::new(world);
    scan_with(world, root, &mut state)
}

fn scan_with(
    world: &mut World,
    root: Entity,
    fill_state: &mut SystemState<Query<FillData>>,
) -> TreeScan {
    let top = world
        .get::<Children>(root)
        .map(|c| c.to_vec())
        .unwrap_or_default();
    let mut scan = TreeScan::default();
    let mut fill_nodes = fill_state.get_mut(world).unwrap();
    fill_world_visuals(
        root,
        None,
        &mut fill_nodes,
        false,
        &top,
        false,
        &mut scan,
        &mut Default::default(),
    );
    scan
}

/// 枠 `frame` と見える節の列 `visited` から組んだ描く列（`viewport` は DIP・`Segment` なら自分の描画面の物理ピクセル）。
pub(crate) fn frame_commands(
    world: &mut World,
    frame: &TreeFrame,
    viewport: Aabb,
    visited: &[(Entity, usize)],
) -> Vec<DrawCommand> {
    let factory = warp_factory();
    let unit: ID2D1Geometry = unsafe {
        factory.CreateRectangleGeometry(&D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        })
    }
    .unwrap()
    .cast()
    .unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    let mut build_state: SystemState<Query<NodeData>> = SystemState::new(world);
    let nodes = build_state.get(world).unwrap();
    build(
        &mut commands,
        &factory,
        &unit,
        viewport,
        &nodes,
        frame,
        visited,
    );
    commands
}

/// WUC の重ねの写し: 描画面ごとの絵 `layers`（絵・整数の物理ピクセルの位置・不透明度）を前から順に、
/// `w×h` の透明な絵へ `SOURCE_OVER` で重ねる（最近傍・整数の位置なので画素はずれずに写る）。
pub(crate) fn composite(w: u32, h: u32, layers: &[(&Pixels, (i32, i32), f32)]) -> Pixels {
    let layers: Vec<_> = layers
        .iter()
        .map(|&(pixels, (x, y), opacity)| Layer {
            pixels,
            transform: Matrix3x2::translation(x as f32, y as f32),
            opacity,
            clip: None,
        })
        .collect();
    composite_layers(w, h, &layers)
}

/// WUC の Visual 1 つの写し（物理ピクセル）。`transform` は描画面の局所 → 親の Visual
/// （`Offset` か `TransformMatrix`）、`clip` は局所の矩形の切り抜きと、それに掛ける
/// `CompositionClip.TransformMatrix`。
pub(crate) struct Layer<'a> {
    pub pixels: &'a Pixels,
    pub transform: Matrix3x2,
    pub opacity: f32,
    pub clip: Option<(D2D_RECT_F, Matrix3x2)>,
}

/// [`composite`] の、行列と切り抜きを持つ形。整数の平行移動は最近傍、ほかは線形で絵を写す。
pub(crate) fn composite_layers(w: u32, h: u32, layers: &[Layer]) -> Pixels {
    let factory = warp_factory();
    draw_to_pixels(w, h, Matrix3x2::identity(), |dc| {
        for l in layers {
            let p = l.pixels;
            let ph = (p.bytes.len() / (p.width as usize * 4)) as u32;
            let bitmap = make_bitmap(dc, p.width, ph, D2D1_BITMAP_OPTIONS_NONE, Some(p));
            let t = l.transform;
            let integer = t.m11 == 1.0
                && t.m22 == 1.0
                && t.m12 == 0.0
                && t.m21 == 0.0
                && t.m31.fract() == 0.0
                && t.m32.fract() == 0.0;
            let mode = if integer {
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR
            } else {
                D2D1_INTERPOLATION_MODE_LINEAR
            };
            let dest = rect(0.0, 0.0, p.width as f32, ph as f32);
            // SAFETY: Windows API 境界。
            unsafe {
                dc.SetTransform(&t);
                if let Some((r, m)) = l.clip {
                    let mask: ID2D1Geometry =
                        factory.CreateRectangleGeometry(&r).unwrap().cast().unwrap();
                    let params = D2D1_LAYER_PARAMETERS1 {
                        contentBounds: rect(f32::MIN, f32::MIN, f32::MAX, f32::MAX),
                        geometricMask: ManuallyDrop::new(Some(mask)),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: m,
                        opacity: 1.0,
                        opacityBrush: ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                    };
                    dc.PushLayer(&params, None);
                    let _ = ManuallyDrop::into_inner(params.geometricMask);
                }
                dc.DrawBitmap(&bitmap, Some(&dest), l.opacity, mode, None, None);
                if l.clip.is_some() {
                    dc.PopLayer();
                }
                dc.SetTransform(&Matrix3x2::identity());
            }
        }
    })
}

/// 列 `commands` を `emit` で `w×h` の透明な的へ再生し、読み戻す。本番と同じく DC6 を cast して渡す。
pub(crate) fn replay_to_pixels(
    commands: &[DrawCommand],
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
) -> Pixels {
    replay(commands, w, h, root_transform, true)
}

/// `replay_to_pixels` と同じだが DC6 を渡さない（ブレンドの描き方が無い Windows の道）。
pub(crate) fn replay_to_pixels_without_blend(
    commands: &[DrawCommand],
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
) -> Pixels {
    replay(commands, w, h, root_transform, false)
}

fn replay(
    commands: &[DrawCommand],
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
    with_blend: bool,
) -> Pixels {
    draw_to_pixels(w, h, root_transform, |dc| {
        let dc6 = if with_blend { dc.cast().ok() } else { None };
        emit(
            dc,
            dc6.as_ref(),
            root_transform,
            commands,
            &mut Default::default(),
        );
        let mut after = Matrix3x2::default();
        // SAFETY: Windows API 境界。
        unsafe { dc.GetTransform(&mut after) };
        assert_eq!(after, root_transform, "emit は DC の変換を根に戻す");
    })
}

/// 木を持たない描画面の今の道（`render_surface`）と同じ形: 根の変換のまま命令の列を 1 度
/// `DrawImage`（`LINEAR`・`SOURCE_OVER`）する。
pub(crate) fn render_list_to_pixels(
    list: &ID2D1CommandList,
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
) -> Pixels {
    draw_to_pixels(w, h, root_transform, |dc| unsafe {
        dc.DrawImage(
            list,
            None,
            None,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        )
    })
}

/// `w×h` の透明な的に `root_transform` を置いて `draw` で描き、読み戻す。
pub(crate) fn draw_to_pixels(
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
    draw: impl FnOnce(&ID2D1DeviceContext),
) -> Pixels {
    draw_to_pixels_as(w, h, root_transform, draw, ComposeMode::U8)
}

/// [`draw_to_pixels`] の的を描画面と同じ scRGB の線形の値として読み、8 ビットのガンマの値へ直す形。
pub(crate) fn draw_to_linear_pixels(
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
    draw: impl FnOnce(&ID2D1DeviceContext),
) -> Pixels {
    draw_to_pixels_as(w, h, root_transform, draw, ComposeMode::F16)
}

/// [`draw_to_pixels`] の的と写し先を合成の色空間 `mode` の形式で作り、読みを 8 ビットのガンマの値へ直す形。
pub(crate) fn draw_to_pixels_as(
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
    draw: impl FnOnce(&ID2D1DeviceContext),
    mode: ComposeMode,
) -> Pixels {
    draw_to_rows(w, h, root_transform, draw, mode, |rows, pitch| Pixels {
        width: w,
        bytes: rows_to_bgra8(rows, pitch, (w, h), mode),
    })
}

/// [`draw_to_pixels_as`] と同じに描き、写し先の行（`mode` の形式のまま・`pitch` バイト刻み）を `read` へ渡す。
pub(crate) fn draw_to_rows<R>(
    w: u32,
    h: u32,
    root_transform: Matrix3x2,
    draw: impl FnOnce(&ID2D1DeviceContext),
    mode: ComposeMode,
    read: impl FnOnce(&[u8], u32) -> R,
) -> R {
    let format = intermediate_format(mode);
    let dc = warp_dc();
    prepare_dc(&dc, mode);
    let target = make_bitmap_as(&dc, w, h, D2D1_BITMAP_OPTIONS_TARGET, None, format);
    let staging = make_bitmap_as(
        &dc,
        w,
        h,
        D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        None,
        format,
    );
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は `pitch` 刻みの `h` 行を指し、最後の行は少なくとも幅×1 画素のバイト。
    unsafe {
        dc.SetTarget(&target);
        dc.BeginDraw();
        dc.SetTransform(&root_transform);
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        draw(&dc);
        dc.EndDraw(None, None).ok().expect("EndDraw");
        dc.SetTarget(None);
        staging.CopyFromBitmap(None, &target, None).unwrap();
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging.Map(D2D1_MAP_OPTIONS_READ, &mut mapped).unwrap();
        let len =
            (h as usize).saturating_sub(1) * mapped.pitch as usize + w as usize * pixel_bytes(mode);
        let rows = std::slice::from_raw_parts(mapped.bits, len);
        let read = read(rows, mapped.pitch);
        staging.Unmap().unwrap();
        read
    }
}
