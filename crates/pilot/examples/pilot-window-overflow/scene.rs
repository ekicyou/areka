//! 窓の合成の絵。根の下に、広げた描画面と、入れ物に入れた子の 2 本を置く。

use std::cell::RefCell;
use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows_core::{Error, Interface, Result};
use windows_numerics::{Vector2, Vector3};

use crate::bindings::{
    Color, CompositionDrawingSurface, CompositionGraphicsDevice, Compositor, ContainerVisual,
    CreateDispatcherQueueController, D2D_RECT_F, D2D1_COLOR_F, D2D1CreateDevice,
    D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
    D3D11CreateDevice, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DesktopWindowTarget,
    DirectXAlphaMode, DirectXPixelFormat, DispatcherQueueController, DispatcherQueueOptions, HWND,
    ICompositionDrawingSurfaceInterop, ICompositionSurface, ICompositionTarget,
    ICompositorDesktopInterop, ICompositorInterop, ID2D1Device, ID2D1DeviceContext, ID3D11Device,
    IDXGIDevice, IVisual2, POINT, RECT, Size, SpriteVisual, Visual,
};
use crate::geometry::{CHILD, STRIPES, View, shift, square};

/// 落とす順は宣言の順。`_queue` は `compositor` より後に落とす。
pub struct Scene {
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    body: SpriteVisual,
    /// 今の描画面と、その大きさ。
    surface: RefCell<Option<((i32, i32), CompositionDrawingSurface)>>,
    graphics: CompositionGraphicsDevice,
    compositor: Compositor,
    _queue: DispatcherQueueController,
}

/// 絵の側の書き込みの所要。
pub struct Cost {
    /// 描画面を作った時間。大きさが同じで使い回した回は `None`。
    pub surface: Option<Duration>,
    pub draw: Duration,
    pub visuals: Duration,
}

impl Scene {
    pub fn new(hwnd: HWND) -> Result<Scene> {
        let queue = dispatcher_queue()?;
        let compositor = Compositor::new()?;
        let interop: ICompositorInterop = compositor.cast()?;
        // SAFETY: 渡す D2D の装置は呼び出しの間生きている。
        let graphics = unsafe { interop.CreateGraphicsDevice(&d2d_device()?)? }.cast()?;
        let desktop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: `hwnd` は呼び手が持つ生きた窓。
        let target: DesktopWindowTarget =
            unsafe { desktop.CreateDesktopWindowTarget(hwnd, true)? }.cast()?;

        let root = compositor.CreateContainerVisual()?;
        let body = compositor.CreateSpriteVisual()?;
        let holder = compositor.CreateContainerVisual()?;
        let child = compositor.CreateSpriteVisual()?;
        let (x, y, side) = CHILD;
        holder
            .cast::<Visual>()?
            .SetOffset(Vector3::new(x as f32, 0.0, 0.0))?;
        let child_visual: Visual = child.cast()?;
        child_visual.SetOffset(Vector3::new(0.0, y as f32, 0.0))?;
        child_visual.SetSize(Vector2::new(side as f32, side as f32))?;
        child.SetBrush(&compositor.CreateColorBrushWithColor(Color {
            a: 255,
            r: 0,
            g: 255,
            b: 0,
        })?)?;
        holder.Children()?.InsertAtTop(&child)?;
        root.Children()?.InsertAtTop(&body)?;
        root.Children()?.InsertAtTop(&holder)?;
        target.cast::<ICompositionTarget>()?.SetRoot(&root)?;

        Ok(Scene {
            _target: target,
            root,
            body,
            surface: RefCell::new(None),
            graphics,
            compositor,
            _queue: queue,
        })
    }

    /// 描画面を余白の分だけ広げて描き直し、根のずらしと描画面の位置を書く。
    pub fn apply(&self, view: &View) -> Result<Cost> {
        let win = view.window();
        let size = (win.right - win.left, win.bottom - win.top);
        let extent = (size.0 as f32, size.1 as f32);
        let mut slot = self.surface.borrow_mut();

        let start = Instant::now();
        let reused = matches!(&*slot, Some((s, _)) if *s == size);
        if !reused {
            let made = self.graphics.CreateDrawingSurface(
                Size {
                    width: extent.0,
                    height: extent.1,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )?;
            let brush = self
                .compositor
                .CreateSurfaceBrushWithSurface(&made.cast::<ICompositionSurface>()?)?;
            self.body
                .cast::<Visual>()?
                .SetSize(Vector2::new(extent.0, extent.1))?;
            self.body.SetBrush(&brush)?;
            *slot = Some((size, made));
        }
        let surface = start.elapsed();

        let start = Instant::now();
        if let Some((_, target)) = &*slot {
            draw(target, view)?;
        }
        let draw = start.elapsed();

        let start = Instant::now();
        let [l, t, ..] = view.insets();
        self.body
            .cast::<Visual>()?
            .SetOffset(Vector3::new(-l as f32, -t as f32, 0.0))?;
        let ((x, y), ratio) = view.root_offset();
        self.root
            .cast::<Visual>()?
            .SetOffset(Vector3::new(x, y, 0.0))?;
        self.root
            .cast::<IVisual2>()?
            .SetRelativeOffsetAdjustment(Vector3::new(ratio, ratio, 0.0))?;
        Ok(Cost {
            surface: (!reused).then_some(surface),
            draw,
            visuals: start.elapsed(),
        })
    }
}

fn draw(surface: &CompositionDrawingSurface, view: &View) -> Result<()> {
    let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
    let mut origin = POINT::default();
    // SAFETY: 更新の矩形は null（全面）で、`origin` は生きた書き込み先。
    let dc: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut origin)? };
    let [l, t, ..] = view.insets();
    let drawn = fill(&dc, view, origin.x + l, origin.y + t);
    // SAFETY: 上の `BeginDraw` と対。描画が失敗した回も閉じる。
    unsafe { interop.EndDraw() }.ok()?;
    drawn
}

/// `(x, y)` は描画先での立つ矩形の左上。
fn fill(dc: &ID2D1DeviceContext, view: &View, x: i32, y: i32) -> Result<()> {
    let rect = |r: &RECT, color: &D2D1_COLOR_F| -> Result<()> {
        let r = shift(*r, x, y);
        let r = D2D_RECT_F {
            left: r.left as f32,
            top: r.top as f32,
            right: r.right as f32,
            bottom: r.bottom as f32,
        };
        // SAFETY: 色・矩形・筆は呼び出しの間生きている。`dc` は `BeginDraw` と `EndDraw` の間に在る。
        unsafe {
            let brush = dc.CreateSolidColorBrush(color, None)?;
            dc.FillRectangle(&r, &brush);
        }
        Ok(())
    };
    // SAFETY: `dc` は `BeginDraw` と `EndDraw` の間に在り、色は既定の透明。
    unsafe {
        dc.SetDpi(96.0, 96.0);
        dc.Clear(Some(&D2D1_COLOR_F::default()));
    }
    for (r, color) in view.opaque_rects() {
        rect(&r, &color)?;
    }
    let block = square(STRIPES);
    let magenta = D2D1_COLOR_F {
        r: 1.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    let black = D2D1_COLOR_F {
        a: 1.0,
        ..Default::default()
    };
    rect(&block, &black)?;
    for left in (block.left..block.right).step_by(2) {
        rect(
            &RECT {
                left,
                right: left + 1,
                ..block
            },
            &magenta,
        )?;
    }
    Ok(())
}

fn dispatcher_queue() -> Result<DispatcherQueueController> {
    let options = DispatcherQueueOptions {
        dwSize: size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_NONE,
    };
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: 出の先は生きた変数で、成功なら所有つきのポインタが入る。
    unsafe {
        CreateDispatcherQueueController(options, &mut raw).ok()?;
        owned(raw)
    }
}

fn d2d_device() -> Result<ID2D1Device> {
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: 要らない出の先は null、`raw` は生きた変数で、成功なら所有つきのポインタが入る。
    let d3d: ID3D11Device = unsafe {
        D3D11CreateDevice(
            std::ptr::null_mut(),
            D3D_DRIVER_TYPE_HARDWARE,
            std::ptr::null_mut(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT as u32,
            std::ptr::null(),
            0,
            D3D11_SDK_VERSION as u32,
            &mut raw,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
        .ok()?;
        owned(raw)?
    };
    let dxgi: IDXGIDevice = d3d.cast()?;
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: `dxgi` は呼び出しの間生きている。出の先は上と同じ。
    unsafe {
        D2D1CreateDevice(dxgi.as_raw(), std::ptr::null(), &mut raw).ok()?;
        owned(raw)
    }
}

/// # Safety
/// `raw` は null か、呼び手が所有する `T` のポインタ。
unsafe fn owned<T: Interface>(raw: *mut c_void) -> Result<T> {
    if raw.is_null() {
        return Err(Error::empty());
    }
    // SAFETY: この関数の約束のとおり。
    Ok(unsafe { T::from_raw(raw) })
}
