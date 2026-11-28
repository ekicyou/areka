//! 箱の文字の描画面の持ち主をシェルの窓の直接の子として挿す・消す口と、字の矩形の当たりのマスク。
//!
//! `surface_swapchain.rs` の子（`#[path]`）。比べの古いテストのために、自前の供給面を窓の子として挿す口も残る。

use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use std::sync::Arc;
use windows::UI::Composition::Compositor;
use wintf::ecs::widget::bitmap_source::AlphaMask;
use wintf::ecs::{AlphaMaskResource, GraphicsCore, HitTest, OwnSurface, Visual, VisualGraphics};

use super::super::{FixedOverlaySeam, Kind, TextSurface, spawn_scroll_node};
use super::{SwapChainSurface, physical_arrangement};
use crate::TextLayerError;
use crate::choice::HitRectPx;
use crate::viewbox_draw::nodes::LineNodes;

/// 字の矩形の集まり（面の左上を原点とする物理 px）を、面の大きさ `size` の当たりのマスクへ焼く。矩形 `[left, right) × [top, bottom)` を外側へ丸めた画素が内で、面の外は切る。
/// マスクは面と同じ物理寸なので、wintf の bounds 相対の比例写像は 1:1 になる。
pub(crate) fn hit_cells_mask(size: (u32, u32), cells: &[HitRectPx]) -> AlphaMask {
    let mut px = Vec::new();
    fill_hit_cells(&mut px, size, cells);
    AlphaMask::from_pbgra32(&px, size.0, size.1, size.0 * 4)
}

/// [`hit_cells_mask`] の画素を `px` へ埋め直す（`clear`＋`resize` は容量を超えるときだけ確保する）。
fn fill_hit_cells(px: &mut Vec<u8>, size: (u32, u32), cells: &[HitRectPx]) {
    let (w, h) = size;
    px.clear();
    px.resize(w as usize * h as usize * 4, 0);
    let span = |lo: f32, hi: f32, len: u32| {
        let clip = |v: f32| v.clamp(0.0, len as f32) as usize;
        clip(lo.floor())..clip(hi.ceil())
    };
    for c in cells {
        for y in span(c.top, c.bottom, h) {
            for x in span(c.left, c.right, w) {
                px[(y * w as usize + x) * 4 + 3] = 255;
            }
        }
    }
}

/// 窓の子の当たりのマスクの覚え: 最後に焼いた字の矩形（焼き直させるときは `None`）・画素の作業場・
/// 今のマスクと予備の 2 枚。矩形が変わるたびに、予備を単独で持てれば焼き直し、持てなければ新しく作る
/// （`areka-emo-present` の `presenter/budget.rs` の 2 枚を入れ替える形）。
#[derive(Default)]
pub(crate) struct HitMaskCache {
    cells: Option<Vec<HitRectPx>>,
    px: Vec<u8>,
    live: Option<Arc<AlphaMask>>,
    spare: Option<Arc<AlphaMask>>,
}

impl HitMaskCache {
    /// 次の [`Self::update`] で同じ矩形でも焼き直させる（面の寸が変わったとき）。
    pub(crate) fn invalidate(&mut self) {
        self.cells = None;
    }

    /// `entity` の当たりのマスクを字の矩形 `cells` へ合わせる。前に焼いた矩形と同じなら何もしない。
    pub(crate) fn update(
        &mut self,
        world: &mut World,
        entity: Entity,
        size: (u32, u32),
        cells: Vec<HitRectPx>,
    ) {
        if self.cells.as_ref() == Some(&cells) {
            return;
        }
        let Some(mut res) = world.get_mut::<AlphaMaskResource>(entity) else {
            tracing::warn!(
                ?entity,
                "箱の文字の面の entity に当たりのマスクが無い——字の矩形でクリックを受けられない"
            );
            return;
        };
        fill_hit_cells(&mut self.px, size, &cells);
        let (w, h) = size;
        let fresh = |px: &[u8]| Arc::new(AlphaMask::from_pbgra32(px, w, h, w * 4));
        let next = match self.spare.take() {
            Some(mut shared) => match Arc::get_mut(&mut shared) {
                Some(mask) => {
                    mask.regenerate_from_pbgra32(&self.px, w, h, w * 4);
                    shared
                }
                // 第三者が参照を握っている（wintf が写しを持つ）: 新しく作る。
                None => fresh(&self.px),
            },
            // 予備がまだ無い（立ち上がりの 2 回）: 新しく作る。
            None => fresh(&self.px),
        };
        res.set_shared(next.clone());
        self.spare = self.live.replace(next);
        self.cells = Some(cells);
    }
}

/// 箱の文字の面の entity が装着の時に持つ当たり判定: マスク判定で、字の矩形は 0 個（何も受けない）。
/// マスクを空のまま（`AlphaMaskResource::new`）にすると wintf は矩形全体の判定へ縮退するので、
/// 必ず面の大きさの空のマスクを入れる。
pub(crate) fn box_hit_components(size: (u32, u32)) -> (HitTest, AlphaMaskResource) {
    let mut mask = AlphaMaskResource::new();
    mask.set(hit_cells_mask(size, &[]));
    (HitTest::alpha_mask(), mask)
}

/// 箱の文字の面の entity の当たりのマスクを、字の矩形の集まりへ差し替える。
/// クリック透過の切り替えと窓のメッセージの振り分けは、どちらもこのマスクを読む。
/// 製品の道は [`HitMaskCache`] を通る（覚えを持たないテストの口）。
#[cfg(test)]
pub(crate) fn set_child_hit_cells(
    world: &mut World,
    entity: Entity,
    size: (u32, u32),
    cells: &[HitRectPx],
) {
    match world.get_mut::<AlphaMaskResource>(entity) {
        Some(mut res) => res.set(hit_cells_mask(size, cells)),
        None => tracing::warn!(
            ?entity,
            "箱の文字の面の entity に当たりのマスクが無い——字の矩形でクリックを受けられない"
        ),
    }
}

impl TextSurface {
    /// 箱の文字の描画面の持ち主を、シェルの窓の `Children` の `index` 番目へ窓の直接の子として挿し
    /// （`index` が子の数を超えれば末尾）、子に送りの節を 1 つ作る。
    ///
    /// 持ち主は物理 px の `Arrangement` と字の矩形のマスクの当たり（装着の時は 0 個＝何も受けない）を持つ。
    /// 提示が [`Self::set_hit_cells`] で字の矩形へ合わせ、[`Self::release`] が部分木ごと消す。
    pub fn attach_window_child(
        world: &mut World,
        window: Entity,
        index: usize,
        physical_size: (u32, u32),
        physical_offset: (f32, f32),
    ) -> Result<TextSurface, TextLayerError> {
        if world.get_entity(window).is_err() {
            tracing::error!(
                ?window,
                "シェルの窓の entity が World に存在しない（箱の文字の面を装着できない）"
            );
            return Err(TextLayerError::Device {
                hresult: 0,
                context: "shell window entity not found",
            });
        }
        // 既に子である entity の並べ替え（bevy の `place`）は範囲外の位置で panic するので、
        // 挿す前の子の数で切り詰める（超えれば末尾）。
        let index = index.min(world.get::<Children>(window).map_or(0, |c| c.len()));
        let owner = world
            .spawn((
                Name::new("emo-text-box-surface"),
                Visual::default(),
                OwnSurface,
                physical_arrangement(physical_size, physical_offset),
                box_hit_components(physical_size),
                ChildOf(window),
            ))
            .id();
        world.entity_mut(window).insert_child(index, owner);
        let scroll = spawn_scroll_node(world, owner);
        world.flush();
        Ok(TextSurface {
            owner,
            size: physical_size,
            kind: Kind::Box(LineNodes::new(scroll), HitMaskCache::default()),
            fixed_overlay: FixedOverlaySeam::default(),
        })
    }
}

/// 箱の文字の描画面の持ち主を部分木ごと消す（`ChildOf` により窓の `Children` からも外れる）。
pub(crate) fn despawn_box_owner(world: &mut World, owner: Entity) {
    if !world.despawn(owner) {
        tracing::warn!(?owner, "箱の文字の面の持ち主が既に居ない");
    }
}

impl SwapChainSurface {
    /// 箱の文字の面の装着（UI スレッド・`&mut World`）: 供給面を作り、
    /// **シェルの窓の直接の子**の entity（`Visual`＋`VisualGraphics`＋物理 px の `Arrangement`＋
    /// 字の矩形のマスクの当たり判定）として窓の `Children` の `index` 番目へ挿す（`index` が子の数を
    /// 超えれば末尾）。
    ///
    /// 当たり判定は表示されている字の矩形の集まりで、装着の時は 0 個（何も受けない）。提示が
    /// [`Self::set_hit_cells`] で入れ替える。届くかどうかはシェルの絵とこの矩形で決まる。
    /// 面は透明で始まり、背景の絵を描かない。作った entity は面が持ち、
    /// [`Self::despawn_window_child`] で消す。
    pub fn attach_window_child(
        world: &mut World,
        window: Entity,
        index: usize,
        compositor: &Compositor,
        core: &GraphicsCore,
        physical_size: (u32, u32),
        physical_offset: (f32, f32),
    ) -> Result<SwapChainSurface, TextLayerError> {
        if world.get_entity(window).is_err() {
            tracing::error!(
                ?window,
                "シェルの窓の entity が World に存在しない（箱の文字の面を装着できない）"
            );
            return Err(TextLayerError::Device {
                hresult: 0,
                context: "shell window entity not found",
            });
        }
        let (mut surface, wuc_visual) = Self::create(compositor, core, physical_size)?;
        // 既に子である entity の並べ替え（bevy の `place`）は範囲外の位置で panic するので、
        // 挿す前の子の数で切り詰める（超えれば末尾）。
        let index = index.min(world.get::<Children>(window).map_or(0, |c| c.len()));
        let child = world
            .spawn((
                Name::new("emo-text-box-surface"),
                Visual::default(),
                VisualGraphics::new(wuc_visual),
                physical_arrangement(physical_size, physical_offset),
                box_hit_components(physical_size),
                ChildOf(window),
            ))
            .id();
        world.entity_mut(window).insert_child(index, child);
        world.flush();
        surface.window_child = Some(child);
        Ok(surface)
    }

    /// 窓の子の面の片付け: 窓の子の entity を消す（`ChildOf` により窓の `Children` からも外れる）。
    pub fn despawn_window_child(self, world: &mut World) {
        let Some(entity) = self.window_child else {
            tracing::warn!("despawn_window_child: 窓の子を持たない面は消さない");
            return;
        };
        if !world.despawn(entity) {
            tracing::warn!(
                ?entity,
                "despawn_window_child: 箱の文字の面の entity が既に居ない"
            );
        }
    }

    /// 箱の文字の面の当たり判定を、表示されている字の矩形の集まり（面の左上を原点とする物理 px）へ
    /// 合わせる。前に焼いた集まりと同じなら何もしない。
    pub fn set_hit_cells(&mut self, world: &mut World, cells: Vec<HitRectPx>) {
        if let Some(entity) = self.window_child {
            self.hit_mask.update(world, entity, self.size, cells);
        }
    }

    /// 窓の子として装着した面の entity。
    pub fn window_child(&self) -> Option<Entity> {
        self.window_child
    }
}

#[cfg(test)]
#[path = "surface_window_child_tests.rs"]
mod window_child_tests;

#[cfg(test)]
#[path = "surface_hit_cells_tests.rs"]
mod hit_cells_tests;
