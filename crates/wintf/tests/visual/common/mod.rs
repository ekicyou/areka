//! Shared helpers for visual tests
//!
//! Compositor を作るテストの本体は `crate::gpu::on_gpu_owner_thread` の中で回す
//! （COM の MTA の初期化と常駐の DispatcherQueue は持ち主のスレッドが済ませている）。

use windows_core::{Interface, Result};
use wintf::com::shared;
use wintf::ecs::{GraphicsCore, WucGraphicsResource};

use crate::bindings::{ContainerVisual, ID2D1Device, Visual};
pub use crate::gpu::VisualExt;

/// wintf の包む構造体の `Visual` の COM の番地（同じ物かの比べに使う）。
pub trait VisualRaw {
    fn as_raw(&self) -> *mut core::ffi::c_void;
}

impl VisualRaw for shared::Visual {
    fn as_raw(&self) -> *mut core::ffi::c_void {
        self.wuc().as_raw()
    }
}

/// WUC: ContainerVisual.Children().InsertAtBottom で子をつなぐ。
pub fn add_child(parent: &shared::Visual, child: &shared::Visual) -> Result<()> {
    parent
        .wuc()
        .cast::<ContainerVisual>()?
        .Children()?
        .InsertAtBottom(child.wuc())?;
    Ok(())
}

/// WUC: 親の `ContainerVisual::Children()` を下から上の順に回し、子のポインタを並べる。
pub fn wuc_children(parent: &shared::Visual) -> Result<Vec<*mut core::ffi::c_void>> {
    let it = parent
        .wuc()
        .cast::<ContainerVisual>()?
        .Children()?
        .cast::<windows_collections::IIterable<Visual>>()?
        .First()?;
    let mut out = Vec::new();
    while it.HasCurrent()? {
        out.push(it.Current()?.as_raw());
        it.MoveNext()?;
    }
    Ok(out)
}

/// Children の順に `InsertAtBottom` した後の、WUC の子の並び（下→上）の期待。
/// 最後の子が最下・最初の子が最上なので、Children の逆順になる。
pub fn expected_wuc_order(
    children_in_ecs_order: &[&shared::Visual],
) -> Vec<*mut core::ffi::c_void> {
    children_in_ecs_order
        .iter()
        .rev()
        .map(|v| v.as_raw())
        .collect()
}

/// WUC ビジュアルファクトリ。テストごとに新規 `WucGraphicsResource` を保持し、
/// そこから実 WUC `Visual`（`SpriteVisual` を基底 `Visual` へ cast）を供給する。
pub struct WucVisualFactory {
    resource: WucGraphicsResource,
}

impl WucVisualFactory {
    /// 引数の `GraphicsCore` の D2D の装置から `WucGraphicsResource` を構築する。
    pub fn new(graphics: &GraphicsCore) -> Result<Self> {
        let d2d = graphics.d2d_device().expect("D2Dデバイスが無効");
        let resource = WucGraphicsResource::new(d2d.as_interface::<ID2D1Device>())?;
        Ok(Self { resource })
    }

    /// 新しい WUC Visual（`SpriteVisual` を基底 `Visual` へ cast）を生成する。
    pub fn create_visual(&self) -> Result<shared::Visual> {
        let compositor = self.resource.compositor().expect("compositor should exist");
        let compositor: &crate::bindings::Compositor = compositor.as_interface();
        let v: Visual = compositor.CreateSpriteVisual()?.cast()?;
        Ok(shared::Visual::new(v))
    }
}
