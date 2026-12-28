//! 文字の区画の描画面の持ち主の取っ手（付け外し・位置・寸・読み戻し）と、固定の層の置き場の印。
//!
//! **層規律**: COM 層——UI スレッド専有。`windows`（D2D/DWrite）を触るのは
//! 本モジュール（子の `surface_window_child` を含む）と draw・viewbox_draw（それぞれの子を含む）・
//! 印の面の `marker_surface` だけ。失敗は log-first（`tracing::error!`＋`Err`）で扱い panic しない。
//!
//! 普通のバルーンの区画は差し込み口の実体を wintf の描画面の持ち主にし、その子の送りの節の下へ行の節を置く。
//! 余白つきの区画だけは、差し込み口を文字の領域のまま残し、ポインタを受けない子を描画面の持ち主にする。
//! 箱の文字の面はシェルの窓の子を描画面の持ち主にし、中の形は普通のバルーンと同じ。
//! 描画面そのもの（寸・入れ物・WUC の描画面）は wintf が持つ。

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use wintf::ecs::color::ComposeMode;
use wintf::ecs::{
    Arrangement, HitTest, LayoutScale, Offset, OwnSurface, PendingSurfaceRead, Size, Visual,
    WorldVisual, enqueue_surface_read,
};

use crate::TextLayerError;
use crate::actor::{Margin, TextArea, TextSlotBinding, clip_shift};
use crate::choice::HitRectPx;
use crate::viewbox_draw::nodes::LineNodes;

#[path = "surface_window_child.rs"]
mod window_child;
use window_child::{HitMaskCache, despawn_box_owner};

/// `windows_core::Error` を [`TextLayerError::Device`]（ログ＋`HRESULT`＋文脈）へ写像する
/// クロージャ（log-first: `error!`＋`Err`・panic 禁止）。crate で 1 つ・場所は `context` で示す。
pub(crate) fn device_err(
    context: &'static str,
) -> impl FnOnce(windows_core::Error) -> TextLayerError {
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
fn quiet_err(context: &'static str) -> impl FnOnce(windows_core::Error) -> TextLayerError {
    move |e| TextLayerError::Device {
        hresult: e.code().0,
        context,
    }
}

/// 待たない読み戻しの札（UI スレッド専有・`Map` を開いたまま持たない）。
pub struct PendingReadBack(PendingSurfaceRead);

impl PendingReadBack {
    /// 待たずに読む（`Map(READ, DO_NOT_WAIT)`）。GPU がまだ使っていれば `Ok(None)`。読めたら
    /// `stride = 幅×4` の密 BGRA を返す。
    ///
    /// **記録を出さない**——失敗は [`TextLayerError::Device`] を返すだけで、記録は wintf か呼び手が 1 件だけ出す。
    pub fn try_finish(&self) -> Result<Option<Vec<u8>>, TextLayerError> {
        self.0
            .try_finish()
            .map_err(quiet_err("PendingSurfaceRead::try_finish"))
    }
}

/// 描画面の持ち主 `owner` の入れ物の写しを積む（待たない）。まだ一度も合成されていなければ `Ok(None)`。
pub(crate) fn begin_owner_read(
    world: &World,
    owner: Entity,
) -> Result<Option<PendingReadBack>, TextLayerError> {
    enqueue_surface_read(world, owner)
        .map(|p| p.map(PendingReadBack))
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
    /// 差し込み口に付けた区画（送りの節と行の節の同期の部品と、差し込み口）。
    Slot(LineNodes, Entity),
    /// シェルの窓の子の箱の文字の描画面の持ち主（送りの節と行の節・字の矩形の当たり）。
    Box(LineNodes, HitMaskCache),
}

/// 文字の区画の描画面の持ち主の取っ手（部品の付け外しと読み戻し）。
///
/// slot の可視性・当たり・寿命は emo-present（`VisualMount`）の領分——差し込み口の `Name`・`Visual`・
/// `HitTest` には触らない。UI スレッド専有。
pub struct TextSurface {
    /// 区画の描画面の持ち主（差し込み口か、差し込み口の子の余白つきの面か、箱の窓の子）。
    owner: Entity,
    /// 文字の領域の物理寸（物理 px＝`ceil(validrect 寸 × k)`）・位置と余白。
    area: TextArea,
    /// 余白つきで作ったか（後から変えない）。
    margined: bool,
    /// 描画面の合成の色空間（この値で行を焼く）。
    compose: ComposeMode,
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

/// 余白込みの面の `Arrangement`（`region_offset` は親から見た文字の領域の左上）。
fn surface_arrangement(area: &TextArea, region_offset: (f32, f32)) -> Arrangement {
    physical_arrangement(
        area.surface_size(),
        (
            region_offset.0 - area.margin.left as f32,
            region_offset.1 - area.margin.top as f32,
        ),
    )
}

/// 送りの節 `scroll` の下の行の節の同期の部品を、余白の分ずらして置く形で作る。
fn line_nodes(scroll: Entity, margin: Margin) -> LineNodes {
    let mut lines = LineNodes::new(scroll);
    lines.set_margin(margin);
    lines
}

impl TextSurface {
    /// 差し込み口 `binding.slot` に文字の領域 `area` の `Arrangement` を書き、描画面の持ち主に `OwnSurface` と
    /// 合成の色空間を足して、その子に送りの節を 1 つ作る（上限は呼び手が確かめた後）。
    ///
    /// 持ち主は差し込み口。余白が在れば、ポインタを受けない子を余白込みの寸で作って持ち主にする。差し込み口は
    /// 矩形全体でポインタを受けるので広げない。
    pub fn attach(
        world: &mut World,
        binding: &TextSlotBinding,
        area: &TextArea,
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
        entity.insert(physical_arrangement(area.region_size, area.offset));
        let margined = area.margin != Margin::default();
        let owner = if margined {
            world
                .spawn((
                    Name::new("emo-text-margin-surface"),
                    Visual::default(),
                    OwnSurface,
                    binding.compose,
                    surface_arrangement(area, (0.0, 0.0)),
                    HitTest::none(),
                    ChildOf(slot),
                ))
                .id()
        } else {
            entity.insert((OwnSurface, binding.compose));
            slot
        };
        let scroll = spawn_scroll_node(world, owner);
        world.flush();
        Ok(TextSurface {
            owner,
            area: *area,
            margined,
            compose: binding.compose,
            kind: Kind::Slot(line_nodes(scroll, area.margin), slot),
            fixed_overlay: FixedOverlaySeam::default(),
        })
    }

    /// 区画の位置・寸・余白の幅を `area` へ合わせる（差がある部品だけ書く）。
    ///
    /// 寸か余白の幅が変わったら、行の鍵を忘れて次の回に全部の行を記録し直させる（箱は当たりも焼き直させる）。
    /// 余白の有無は作るときに決まる——余白なしで作った面に余白を渡すと `error!` を残し、余白 0 として合わせる。
    pub(crate) fn set_area(&mut self, world: &mut World, area: &TextArea) {
        let mut area = *area;
        if !self.margined && area.margin != Margin::default() {
            tracing::error!(
                owner = ?self.owner,
                margin = ?area.margin,
                "余白なしで作った文字の面に余白を付けられない——作り直しが要る（余白 0 のまま描く）"
            );
            area.margin = Margin::default();
        }
        if (self.area.region_size, self.area.margin) != (area.region_size, area.margin) {
            let lines = self.lines_mut();
            lines.forget();
            lines.set_margin(area.margin);
            if let Kind::Box(_, hit) = &mut self.kind {
                hit.invalidate();
            }
        }
        let mut place = |entity: Entity, next: Arrangement| {
            if let Some(mut arrangement) = world.get_mut::<Arrangement>(entity) {
                arrangement.set_if_neq(next);
            }
        };
        let region_offset = match self.slot_owner() {
            Some(slot) if slot != self.owner => {
                place(slot, physical_arrangement(area.region_size, area.offset));
                (0.0, 0.0)
            }
            _ => area.offset,
        };
        place(self.owner, surface_arrangement(&area, region_offset));
        self.area = area;
    }

    /// 送りの節。
    #[cfg(test)]
    pub(crate) fn scroll_node(&self) -> Entity {
        match &self.kind {
            Kind::Slot(lines, _) | Kind::Box(lines, _) => lines.scroll(),
        }
    }

    /// 行の節の同期の部品の読み口。
    pub(crate) fn lines(&self) -> &LineNodes {
        match &self.kind {
            Kind::Slot(lines, _) | Kind::Box(lines, _) => lines,
        }
    }

    /// 送りの節と行の節の同期の部品。
    pub(crate) fn lines_mut(&mut self) -> &mut LineNodes {
        match &mut self.kind {
            Kind::Slot(lines, _) | Kind::Box(lines, _) => lines,
        }
    }

    /// 区画の描画面の持ち主。
    pub fn owner(&self) -> Entity {
        self.owner
    }

    /// 描画面の合成の色空間。
    pub(crate) fn compose(&self) -> ComposeMode {
        self.compose
    }

    /// 面の物理寸（余白込み・読み戻しの画素の寸）。
    pub fn size(&self) -> (u32, u32) {
        self.area.surface_size()
    }

    /// 文字の領域の物理寸（余白を含まない）。
    pub(crate) fn region_size(&self) -> (u32, u32) {
        self.area.region_size
    }

    /// 余白つきで作ったか（今の幅が 0 でも、余白つきで作った面には後から余白を付けられる）。
    pub(crate) fn is_margined(&self) -> bool {
        self.margined
    }

    /// 文字の領域の外の余白（面の左上から文字の領域の左上までが左と上）。
    pub fn margin(&self) -> Margin {
        self.area.margin
    }

    /// 区画の画素の写しを積む（待たない）。まだ一度も合成されていなければ `Ok(None)`。
    ///
    /// **記録を出さない**——失敗の記録は wintf か呼び手が 1 度だけ残す。
    pub fn begin_read_back(
        &self,
        world: &World,
    ) -> Result<Option<PendingReadBack>, TextLayerError> {
        begin_owner_read(world, self.owner)
    }

    /// 区画の画素を待って読む（BGRA 密配列・テストと例だけ）。まだ合成していなければ `error!`＋`Err`。
    pub fn read_back(&self, world: &World) -> Result<Vec<u8>, TextLayerError> {
        read_owner(world, self.owner)
    }

    /// 片付け: 差し込み口の区画は送りの節（余白つきなら余白つきの面）を部分木ごと消し、差し込み口から `OwnSurface` と合成の色空間を外して `Arrangement` を
    /// 既定へ戻す（差し込み口の entity と窓の `Children` の並びは残る）。差し込み口が先に消えていれば
    /// （バルーンの切り替え）、部分木も一緒に消えているので何もしない。箱の文字の面は持ち主を部分木ごと消す。
    pub fn release(self, world: &mut World) {
        let (lines, slot) = match self.kind {
            Kind::Box(..) => return despawn_box_owner(world, self.owner),
            Kind::Slot(lines, slot) => (lines, slot),
        };
        let part = if self.owner == slot {
            lines.scroll()
        } else {
            self.owner
        };
        let Ok(mut slot) = world.get_entity_mut(slot) else {
            tracing::debug!(
                ?slot,
                "release: 差し込み口が先に消えている——文字の区画も一緒に消えたので何もしない"
            );
            return;
        };
        slot.remove::<(OwnSurface, ComposeMode)>();
        slot.insert(Arrangement::default());
        if let Ok(part) = world.get_entity_mut(part) {
            part.despawn();
        }
        world.flush();
    }

    /// 箱の文字の面の当たり判定を字の矩形の集まり（文字の領域の左上を原点とする物理 px）へ合わせる（差し込み口の区画は何もしない）。
    pub fn set_hit_cells(&mut self, world: &mut World, mut cells: Vec<HitRectPx>) {
        let size = self.size();
        let TextArea {
            region_size,
            margin,
            ..
        } = self.area;
        if margin != Margin::default() {
            cells = cells
                .into_iter()
                .filter_map(|cell| {
                    // ずらした後に丸めると、f32 の桁落ちで画素が 1 つ変わりうる。
                    let outward = HitRectPx {
                        left: cell.left.floor(),
                        top: cell.top.floor(),
                        right: cell.right.ceil(),
                        bottom: cell.bottom.ceil(),
                    };
                    clip_shift(outward, region_size, &margin)
                })
                .collect();
        }
        match &mut self.kind {
            Kind::Box(_, hit) => hit.update(world, self.owner, size, cells),
            Kind::Slot(..) => {}
        }
    }

    /// 差し込み口に付けた区画ならその差し込み口（箱の区画は `None`）。
    pub(crate) fn slot_owner(&self) -> Option<Entity> {
        match &self.kind {
            Kind::Slot(_, slot) => Some(*slot),
            Kind::Box(..) => None,
        }
    }

    /// 窓の子として装着した面の entity（差し込み口の区画は `None`）。
    pub fn window_child(&self) -> Option<Entity> {
        match &self.kind {
            Kind::Slot(..) => None,
            Kind::Box(..) => Some(self.owner),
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
