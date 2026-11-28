//! 文字の区画の描画面の持ち主の取っ手（付け外し・位置・寸・読み戻し）と、固定の層の置き場の印。
//!
//! **層規律**: COM 層——UI スレッド専有。`windows`（DXGI/WUC）を触るのは
//! 本モジュール（子の `surface_swapchain`・`surface_window_child` を含む）と draw・viewbox_draw（それぞれの子を含む）・
//! 印の面の `marker_surface` だけ。失敗は log-first（`tracing::error!`＋`Err`）で扱い panic しない。
//!
//! 普通のバルーンの区画は差し込み口の実体を wintf の描画面の持ち主にし、その子の送りの節の下へ行の節を置く。
//! 箱の文字の面はシェルの窓の子を描画面の持ち主にし、中の形は普通のバルーンと同じ。
//! 描画面そのもの（寸・入れ物・WUC の描画面）は wintf が持つ。

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use wintf::ecs::{
    Arrangement, HitTest, LayoutScale, Offset, OwnSurface, PendingSurfaceRead, Size, Visual,
    WorldVisual, enqueue_surface_read,
};

use crate::TextLayerError;
use crate::actor::TextSlotBinding;
use crate::choice::HitRectPx;
use crate::viewbox_draw::nodes::LineNodes;

#[path = "surface_swapchain.rs"]
mod swapchain;
pub use swapchain::SwapChainSurface;
use swapchain::window_child::{HitMaskCache, despawn_box_owner};

/// `windows_core::Error` を [`TextLayerError::Device`]（ログ＋`HRESULT`＋文脈）へ写像する
/// クロージャ（log-first: `error!`＋`Err`・panic 禁止）。crate で 1 つ・場所は `context` で示す。
pub(crate) fn device_err(
    context: &'static str,
) -> impl FnOnce(windows::core::Error) -> TextLayerError {
    move |e| {
        let hresult = e.code().0;
        tracing::error!(hresult, context, "D3D/DXGI/D2D/WUC 呼び出しが失敗");
        TextLayerError::Device { hresult, context }
    }
}

/// `Option` が `None`（本来到達しない成功時 None・デバイス未初期化・entity 不在）を
/// [`TextLayerError::Device`] にする（log-first・crate で 1 つ）。
pub(crate) fn none_err(context: &'static str) -> TextLayerError {
    tracing::error!(
        context,
        "必須リソースが欠落（デバイス未初期化 または 前提 entity 不在）"
    );
    TextLayerError::Device {
        hresult: 0,
        context,
    }
}

/// 記録を出さない [`TextLayerError::Device`] への写像（記録は失敗の起きた所か呼び手が 1 件だけ出す）。
fn quiet_err(context: &'static str) -> impl FnOnce(windows::core::Error) -> TextLayerError {
    move |e| TextLayerError::Device {
        hresult: e.code().0,
        context,
    }
}

/// 待たない読み戻しの札（UI スレッド専有・`Map` を開いたまま持たない）。
pub struct PendingReadBack(Pending);

enum Pending {
    Container(PendingSurfaceRead),
    Staging(swapchain::PendingStaging),
}

impl PendingReadBack {
    /// 待たずに読む（`Map(READ, DO_NOT_WAIT)`）。GPU がまだ使っていれば `Ok(None)`。読めたら
    /// `stride = 幅×4` の密 BGRA を返す。
    ///
    /// **記録を出さない**——失敗は [`TextLayerError::Device`] を返すだけで、記録は wintf か呼び手が 1 件だけ出す。
    pub fn try_finish(&self) -> Result<Option<Vec<u8>>, TextLayerError> {
        match &self.0 {
            Pending::Container(p) => p
                .try_finish()
                .map_err(quiet_err("PendingSurfaceRead::try_finish")),
            Pending::Staging(p) => p.try_finish(),
        }
    }
}

/// 描画面の持ち主 `owner` の入れ物の写しを積む（待たない）。まだ一度も合成されていなければ `Ok(None)`。
pub(crate) fn begin_owner_read(
    world: &World,
    owner: Entity,
) -> Result<Option<PendingReadBack>, TextLayerError> {
    enqueue_surface_read(world, owner)
        .map(|p| p.map(|p| PendingReadBack(Pending::Container(p))))
        .map_err(quiet_err("enqueue_surface_read"))
}

/// 描画面の持ち主 `owner` の入れ物を待って読む。まだ合成していなければ `error!`＋`Err`。
pub(crate) fn read_owner(world: &World, owner: Entity) -> Result<Vec<u8>, TextLayerError> {
    match enqueue_surface_read(world, owner) {
        Ok(Some(pending)) => pending
            .finish()
            .map_err(quiet_err("PendingSurfaceRead::finish")),
        Ok(None) => Err(none_err("描画面がまだ合成されていない")),
        Err(e) => Err(quiet_err("enqueue_surface_read")(e)),
    }
}

/// `\_b --option=fixed` 固定層（スクロールに追従しない画像層）の置き場の**型シーム**（実挙動なし）。
///
/// 固定の層を置くときは、区画の描画面の部分木の外、同じ窓の子として区画の持ち主の直前（印より奥）に置く。
/// 区画の描画面の部分木には送りの節と行の節のほかを置かないので、固定の層は区画の写しに入らない。
/// `#[non_exhaustive]`＋フィールドなし＝crate 外から意味を持たせられない構造保証で、今は型だけ。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedOverlaySeam {}

/// 区画の描き先の種類。
enum Kind {
    /// 差し込み口を描画面の持ち主にした区画（送りの節と行の節の同期の部品を持つ）。
    Slot(LineNodes),
    /// シェルの窓の子の箱の文字の描画面の持ち主（送りの節と行の節・字の矩形の当たり）。
    Box(LineNodes, HitMaskCache),
    /// 窓の子として挿した自前のスワップチェーンの供給面（比べの古いテストだけが作る）。
    #[cfg_attr(not(test), expect(dead_code))]
    WindowChild(SwapChainSurface),
}

/// 文字の区画の描画面の持ち主の取っ手（部品の付け外しと読み戻し）。
///
/// slot の可視性・当たり・寿命は emo-present（`VisualMount`）の領分——差し込み口の `Name`・`Visual`・
/// `HitTest` には触らない。UI スレッド専有。
pub struct TextSurface {
    /// 区画の描画面の持ち主（差し込み口か、箱の窓の子）。
    owner: Entity,
    /// 区画の物理寸（物理 px＝`ceil(validrect 寸 × k)`）。
    size: (u32, u32),
    kind: Kind,
    #[allow(dead_code)]
    fixed_overlay: FixedOverlaySeam,
}

/// 物理 px 直接の `Arrangement`（拡大 1・寸＝物理寸・offset＝窓クライアント原点基準の物理 px）。
pub(crate) fn physical_arrangement(size: (u32, u32), offset: (f32, f32)) -> Arrangement {
    Arrangement {
        offset: Offset {
            x: offset.0,
            y: offset.1,
        },
        scale: LayoutScale::default(),
        size: Size {
            width: size.0 as f32,
            height: size.1 as f32,
        },
    }
}

impl TextSurface {
    /// 差し込み口 `binding.slot` に `OwnSurface` と物理 px の `Arrangement` を足し、子に送りの節を 1 つ作る。
    ///
    /// - `physical_size`: `ceil(validrect 寸 × k)`（上限は呼び手が確かめた後）
    /// - `physical_offset`: validrect 原点 × k（窓クライアント原点基準の物理 px）
    pub fn attach(
        world: &mut World,
        binding: &TextSlotBinding,
        physical_size: (u32, u32),
        physical_offset: (f32, f32),
    ) -> Result<TextSurface, TextLayerError> {
        let slot = binding.slot;
        let Ok(mut entity) = world.get_entity_mut(slot) else {
            tracing::error!(
                ?slot,
                "text_slot entity が World に存在しない（装着不能・binding が古い可能性）"
            );
            return Err(TextLayerError::Device {
                hresult: 0,
                context: "text_slot entity not found",
            });
        };
        entity.insert((
            OwnSurface,
            physical_arrangement(physical_size, physical_offset),
        ));
        let scroll = spawn_scroll_node(world, slot);
        world.flush();
        Ok(TextSurface {
            owner: slot,
            size: physical_size,
            kind: Kind::Slot(LineNodes::new(scroll)),
            fixed_overlay: FixedOverlaySeam::default(),
        })
    }

    /// 自前の供給面を窓の子として挿す古い形（比べの古いテストだけ）。
    #[cfg(test)]
    pub(crate) fn attach_legacy_window_child(
        world: &mut World,
        window: Entity,
        index: usize,
        compositor: &windows::UI::Composition::Compositor,
        core: &wintf::ecs::GraphicsCore,
        physical_size: (u32, u32),
        physical_offset: (f32, f32),
    ) -> Result<TextSurface, TextLayerError> {
        let legacy = SwapChainSurface::attach_window_child(
            world,
            window,
            index,
            compositor,
            core,
            physical_size,
            physical_offset,
        )?;
        let owner = legacy
            .window_child()
            .ok_or_else(|| none_err("attach_window_child: window child"))?;
        Ok(TextSurface {
            owner,
            size: physical_size,
            kind: Kind::WindowChild(legacy),
            fixed_overlay: FixedOverlaySeam::default(),
        })
    }

    /// 区画の位置だけを書く（差があるときだけ・寸は変えない）。
    pub(crate) fn set_offset(&mut self, world: &mut World, physical_offset: (f32, f32)) {
        if let Some(mut arrangement) = world.get_mut::<Arrangement>(self.owner)
            && (arrangement.offset.x, arrangement.offset.y) != physical_offset
        {
            arrangement.offset = Offset {
                x: physical_offset.0,
                y: physical_offset.1,
            };
        }
    }

    /// 区画の寸を書き（差があるときだけ）、行の鍵を忘れて次の回に全部の行を記録し直させる（箱は当たりも
    /// 焼き直させる）。自前の供給面は寸を変えられないので何もしない。
    pub(crate) fn set_size(&mut self, world: &mut World, physical_size: (u32, u32)) {
        if self.size == physical_size {
            return;
        }
        match &mut self.kind {
            Kind::Slot(lines) => lines.forget(),
            Kind::Box(lines, hit) => {
                lines.forget();
                hit.invalidate();
            }
            Kind::WindowChild(_) => return,
        }
        if let Some(mut arrangement) = world.get_mut::<Arrangement>(self.owner) {
            arrangement.size = Size {
                width: physical_size.0 as f32,
                height: physical_size.1 as f32,
            };
        }
        self.size = physical_size;
    }

    /// 送りの節（自前の供給面は持たない）。
    #[cfg(test)]
    pub(crate) fn scroll_node(&self) -> Option<Entity> {
        match &self.kind {
            Kind::Slot(lines) | Kind::Box(lines, _) => Some(lines.scroll()),
            Kind::WindowChild(_) => None,
        }
    }

    /// 送りの節と行の節の同期の部品（自前の供給面は `None`）。
    pub(crate) fn lines_mut(&mut self) -> Option<&mut LineNodes> {
        match &mut self.kind {
            Kind::Slot(lines) | Kind::Box(lines, _) => Some(lines),
            Kind::WindowChild(_) => None,
        }
    }

    /// 区画の描画面の持ち主。
    pub fn owner(&self) -> Entity {
        self.owner
    }

    /// 区画の物理寸。
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// 自前の供給面へ描く道（比べの古いテストの面だけ）。
    pub(crate) fn legacy_mut(&mut self) -> Option<&mut SwapChainSurface> {
        match &mut self.kind {
            Kind::WindowChild(legacy) => Some(legacy),
            _ => None,
        }
    }

    /// [`Self::legacy_mut`] の読むだけの口（比較専用オラクルとテスト）。
    #[cfg(test)]
    pub(crate) fn legacy(&self) -> Option<&SwapChainSurface> {
        match &self.kind {
            Kind::WindowChild(legacy) => Some(legacy),
            _ => None,
        }
    }

    /// 区画の画素の写しを積む（待たない）。まだ一度も合成されていなければ `Ok(None)`。
    ///
    /// **記録を出さない**——失敗の記録は wintf か供給面の呼び手が 1 度だけ残す。
    pub fn begin_read_back(
        &self,
        world: &World,
    ) -> Result<Option<PendingReadBack>, TextLayerError> {
        match &self.kind {
            Kind::Slot(_) | Kind::Box(..) => begin_owner_read(world, self.owner),
            Kind::WindowChild(legacy) => legacy.begin_read_back().map(Some),
        }
    }

    /// 区画の画素を待って読む（BGRA 密配列・テストと例だけ）。まだ合成していなければ `error!`＋`Err`。
    pub fn read_back(&self, world: &World) -> Result<Vec<u8>, TextLayerError> {
        match &self.kind {
            Kind::Slot(_) | Kind::Box(..) => read_owner(world, self.owner),
            Kind::WindowChild(legacy) => legacy.read_back(),
        }
    }

    /// 片付け: 差し込み口の区画は送りの節を部分木ごと消し、差し込み口から `OwnSurface` を外して `Arrangement` を
    /// 既定へ戻す（差し込み口の entity と窓の `Children` の並びは残る）。差し込み口が先に消えていれば
    /// `warn!` して何もしない。箱の文字の面は持ち主を部分木ごと消す。
    pub fn release(self, world: &mut World) {
        let lines = match self.kind {
            Kind::WindowChild(legacy) => return legacy.despawn_window_child(world),
            Kind::Box(..) => return despawn_box_owner(world, self.owner),
            Kind::Slot(lines) => lines,
        };
        let Ok(mut slot) = world.get_entity_mut(self.owner) else {
            tracing::warn!(
                slot = ?self.owner,
                "release: 差し込み口の entity が居ない——文字の区画を外せない"
            );
            return;
        };
        slot.remove::<OwnSurface>();
        slot.insert(Arrangement::default());
        if let Ok(scroll) = world.get_entity_mut(lines.scroll()) {
            scroll.despawn();
        }
        world.flush();
    }

    /// 箱の文字の面の当たり判定を字の矩形の集まりへ合わせる（差し込み口の区画は何もしない）。
    pub fn set_hit_cells(&mut self, world: &mut World, cells: Vec<HitRectPx>) {
        match &mut self.kind {
            Kind::Box(_, hit) => hit.update(world, self.owner, self.size, cells),
            Kind::WindowChild(legacy) => legacy.set_hit_cells(world, cells),
            Kind::Slot(_) => {}
        }
    }

    /// 窓の子として装着した面の entity（差し込み口の区画は `None`）。
    pub fn window_child(&self) -> Option<Entity> {
        match &self.kind {
            Kind::Slot(_) => None,
            Kind::Box(..) => Some(self.owner),
            Kind::WindowChild(legacy) => legacy.window_child(),
        }
    }
}

/// 描画面の持ち主 `owner` の子に送りの節を 1 つ作る。
fn spawn_scroll_node(world: &mut World, owner: Entity) -> Entity {
    world
        .spawn((
            Name::new("emo-text-scroll"),
            Visual::default(),
            WorldVisual::PENDING,
            Arrangement::default(),
            HitTest::none(),
            ChildOf(owner),
        ))
        .id()
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
