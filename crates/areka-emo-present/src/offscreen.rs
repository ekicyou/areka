//! 画面の外の描き手（`OffscreenRenderer`）。使い捨ての描画の木に計画を写し、原寸の絵に描いて読む。

use areka_emo_atlas::AtlasTable;
use areka_emo_compose::{
    AssetColorSpace, BindSet, ComposeError, ComposeMode, ComposedSurface, Composer, DrawPlan,
    EmoWorld, PatternState,
};
use bevy_ecs::prelude::*;
use windows_numerics::Matrix3x2;
use wintf::com::shared::D2D1Device;
use wintf::ecs::{GraphicsCore, Visual, render_tree_offscreen_in, warp_d2d_device};
use wintf::numerics::Aabb;

use crate::bindings::ID2D1Device;
use crate::command::{PresentError, device_err};
use crate::compose_mode::root_compose_mode;
use crate::draw_nodes::{DrawNodes, place};
use crate::gpu_atlas::{GpuAtlas, LeafTone};

/// 画面の外の描き手。`--offline-dump`・WARP のテスト・書き出しの共通の入口。
pub struct OffscreenRenderer {
    device: D2D1Device,
    composer: Composer,
    gpu: Option<GpuAtlas>,
}

impl OffscreenRenderer {
    /// 画面と同じ hardware の装置で作る。
    pub fn hardware() -> Result<Self, PresentError> {
        Ok(Self::on(hardware_device()?))
    }

    /// WARP の装置（プロセスで 1 つ）で作る。
    pub fn warp() -> Result<Self, PresentError> {
        let device = warp_d2d_device().map_err(device_err("warp_d2d_device(offscreen)", None))?;
        Ok(Self::on(device))
    }

    fn on(device: D2D1Device) -> Self {
        Self {
            device,
            composer: Composer::new(),
            gpu: None,
        }
    }

    /// 面 `surface_id` の計画を組み、原寸に描いた乗算済み BGRA を返す。
    pub fn render(
        &mut self,
        world: &EmoWorld,
        atlas: &AtlasTable,
        surface_id: u32,
        binds: &BindSet,
        pattern: &PatternState,
    ) -> Result<ComposedSurface, PresentError> {
        let plan = self
            .composer
            .plan(world, atlas, surface_id, binds, pattern)?;
        if !self.gpu.as_ref().is_some_and(|g| g.is_for(atlas)) {
            self.gpu = Some(GpuAtlas::new(&self.device, atlas)?);
        }
        let gpu = self.gpu.as_mut().expect("直前に用意した");
        Self::render_plan(gpu, &plan, world.compose_mode(), world.asset_space())
    }

    /// `gpu` の装置で計画を、合成の色空間 `compose` の入れ物に、葉を素材の色空間 `asset` から直して原寸に描く。描けなければ `ComposeError::Render`（`error!` は描く口が残す）。
    pub(crate) fn render_plan(
        gpu: &mut GpuAtlas,
        plan: &DrawPlan,
        compose: ComposeMode,
        asset: AssetColorSpace,
    ) -> Result<ComposedSurface, PresentError> {
        let extent = (plan.extent.w, plan.extent.h);
        Self::render_plan_at(gpu, plan, compose, asset, extent, [0.0; 4])
    }

    /// 計画を `size` の大きさに縮めて描く（軸ごとの係数で外形の全部を `size` に収める）。
    /// `reveal`（原寸・絵の向きの左上右下）は間引きの窓枠だけを広げ、絵の大きさと原点は変えない。
    pub(crate) fn render_plan_at(
        gpu: &mut GpuAtlas,
        plan: &DrawPlan,
        compose: ComposeMode,
        asset: AssetColorSpace,
        size: (u32, u32),
        reveal: [f32; 4],
    ) -> Result<ComposedSurface, PresentError> {
        let (w, h) = (plan.extent.w, plan.extent.h);
        let transform = if size == (w, h) {
            Matrix3x2::identity()
        } else {
            Matrix3x2::scale(size.0 as f32 / w as f32, size.1 as f32 / h as f32)
        };
        let mut world = World::new();
        let root = world
            .spawn((
                Visual::default(),
                place(0, 0, w, h),
                root_compose_mode(compose),
            ))
            .id();
        DrawNodes::new(root).sync(&mut world, gpu, plan, LeafTone::of(asset, compose))?;
        let [left, top, right, bottom] = reveal;
        let view = Aabb::new(0.0 - left, 0.0 - top, w as f32 + right, h as f32 + bottom);
        let image = render_tree_offscreen_in(
            gpu.device().as_interface::<ID2D1Device>(),
            &mut world,
            root,
            size,
            transform,
            view,
        )
        .map_err(|e| ComposeError::Render {
            surface: plan.surface_id,
            reason: e.to_string(),
        })?;
        Ok(ComposedSurface::from_bytes(
            image.width,
            image.height,
            image.bytes,
        ))
    }
}

/// 画面と同じ hardware の装置を新しく作る。
pub(crate) fn hardware_device() -> Result<D2D1Device, PresentError> {
    let core = GraphicsCore::new().map_err(device_err("GraphicsCore::new(offscreen)", None))?;
    Ok(core
        .d2d_device()
        .cloned()
        .expect("作ったばかりの GraphicsCore は装置を持つ"))
}

#[cfg(test)]
#[path = "offscreen_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "draw_methods_warp_tests.rs"]
pub(crate) mod draw_methods_warp_tests;

#[cfg(test)]
#[path = "offscreen_emo2_tests.rs"]
mod emo2_tests;

#[cfg(test)]
#[path = "element_fit_warp_tests.rs"]
mod element_fit_warp_tests;

#[cfg(test)]
#[path = "element_alpha_warp_tests.rs"]
mod element_alpha_warp_tests;

#[cfg(test)]
#[path = "look_warp_tests.rs"]
mod look_warp_tests;

#[cfg(test)]
#[path = "look_group_warp_tests.rs"]
mod look_group_warp_tests;

#[cfg(test)]
#[path = "dissolve_dots_warp_tests.rs"]
mod dissolve_dots_warp_tests;
