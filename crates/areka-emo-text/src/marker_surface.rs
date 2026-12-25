//! # marker_surface — 印の面（スクロールの矢印）の描画面の持ち主・矢印の節・当たり・読み戻し・片付け
//!
//! `actor.rs` の子（`#[path]`）。場所ごとに 1 つ、窓の直接の子として文字の面の**直前**に描画面の持ち主を挿す
//! （wintf の `Children` は先頭ほど手前＝文字より手前・バルーンの絵より手前）。出ている矢印 1 つにつき
//! 1 つの節を持ち主の子に置き、矢印の絵を拡大率どおりの位置と大きさへ、バルーンの絵と同じ
//! `D2D1_INTERPOLATION_MODE_LINEAR` で命令の列に記録する。
//!
//! 当たりは矢印が出ているときだけ持ち主の入れ物の α ≥ 128（`HitTest::surface_alpha()`）、出ていなければ
//! `HitTest::none()`（矩形全体の当たりへ縮退させない）。
//!
//! 押下の届き方（押下の受け口が読む事実）: wintf の当たり判定は窓の `Children` を**末尾から**
//! 走査する（`DepthFirstReversePostOrder`）。印の持ち主は文字の面と絵より前に並ぶので、矢印の下の絵が
//! α ≥ 0.5 ならその絵の entity が、透けていれば印の持ち主が押下の送り手になる。どちらでも
//! 泡立ちの道は「送り手 → 窓」で、押下は窓（普通のバルーンは**バルーンの窓**、箱は**シェル（キャラクター）
//! の窓**）の `OnPointerPressed` が受ける。矢印かどうかは送り手の entity でなく、点の座標と入れ物の α で決める
//! （`marker_at_point`）。

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::LeafTone;
use areka_emo_present::balloon_marker::MarkerImage;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use windows_core::Interface;
use windows_numerics::Matrix3x2;
use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1DeviceContext};
use wintf::ecs::color::{ComposeMode, intermediate_format, prepare_dc};
use wintf::ecs::{
    AlphaRead, Arrangement, HitTest, OwnSurface, Visual, VisualDrawContent, surface_alpha_at,
};
use wintf::numerics::{Aabb, RectF};

use super::present::{MAX_SURFACE_AREA, MAX_SURFACE_SIDE, over_surface_limit};
use crate::TextLayerError;
use crate::bindings::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_PIXEL_FORMAT,
    DXGI_FORMAT_B8G8R8A8_UNORM, ID2D1Bitmap1, ID2D1ColorContext, ID2D1DeviceContext, ID2D1Image,
};
use crate::region::ScaleContract;
use crate::scroll_marker::MarkerKind;
use crate::surface::{
    PendingReadBack, begin_owner_read, device_err, physical_arrangement, read_owner,
};

/// 面に描く 1 つの矢印: 種類・左上（面の左上を原点とする image px）・絵（原寸・乗算済み BGRA）。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMarker {
    pub kind: MarkerKind,
    pub at: (i64, i64),
    pub image: Arc<MarkerImage>,
}

/// 覚えた矢印の絵 1 枚（元の絵・合成の色空間・D2D の絵）。
type HeldArrow = (Arc<MarkerImage>, ComposeMode, ID2D1Bitmap1);

/// 場所の矢印の絵（上と下で 1 枚ずつ）。印の面が作り直されても残る。
#[derive(Default)]
pub(crate) struct ArrowPictures {
    held: RefCell<[Option<HeldArrow>; 2]>,
    /// 作った枚数。
    #[cfg(test)]
    pub(crate) made: std::cell::Cell<u32>,
}

impl ArrowPictures {
    /// `marker` の絵。前と同じ `Arc`・同じ色空間なら覚えた物を返し、違えば作って入れ替える。
    /// 作れなければ `Err`（覚えは前のまま）。
    fn picture(
        &self,
        dc: &ID2D1DeviceContext,
        marker: &PlacedMarker,
        mode: ComposeMode,
    ) -> Result<ID2D1Bitmap1, TextLayerError> {
        let slot = marker.kind as usize;
        if let Some((image, compose, bitmap)) = &self.held.borrow()[slot]
            && Arc::ptr_eq(image, &marker.image)
            && *compose == mode
        {
            return Ok(bitmap.clone());
        }
        let bitmap = marker_bitmap(dc, &marker.image, mode)?;
        #[cfg(test)]
        self.made.update(|n| n + 1);
        self.held.borrow_mut()[slot] = Some((Arc::clone(&marker.image), mode, bitmap.clone()));
        Ok(bitmap)
    }
}

/// 場所ごとに 1 つの印の描画面の持ち主の取っ手（窓の直接の子と、その子の矢印の節）。
pub struct MarkerSurface {
    owner: Entity,
    size: (u32, u32),
    /// 窓のクライアント原点から持ち主の左上までの物理 px（当たりの写しの原点）。
    offset: (f32, f32),
    /// 最後に書けた矢印（次のフレームの「前と同じか」の比べと当たりの矩形）。
    drawn: Vec<PlacedMarker>,
    /// 最後に書けた拡大率（まだ書いていなければ `None`）。
    scale: Option<f32>,
    nodes: Vec<Entity>,
    /// 描画面の合成の色空間（この値で矢印の絵を作る）。
    compose: ComposeMode,
    pictures: Rc<ArrowPictures>,
}

impl MarkerSurface {
    /// 矢印の絵の覚えを、場所の物へ替える。
    pub(crate) fn with_pictures(self, pictures: Rc<ArrowPictures>) -> MarkerSurface {
        MarkerSurface { pictures, ..self }
    }

    /// 窓の `Children` の `child_index` 番目（文字の面の位置＝文字の面を 1 つ後ろへ送る）へ、物理寸
    /// `physical_size`・窓のクライアント原点からの物理 px `physical_offset` の印の持ち主を挿す。
    /// 持ち主は矢印の節を持たず、何にも当たらない形で始まる。
    pub fn attach(
        world: &mut World,
        window: Entity,
        compose: ComposeMode,
        child_index: usize,
        physical_size: (u32, u32),
        physical_offset: (f32, f32),
    ) -> Result<MarkerSurface, TextLayerError> {
        if world.get_entity(window).is_err() {
            tracing::error!(
                ?window,
                "窓の entity が World に存在しない（印の面を挿せない）"
            );
            return Err(TextLayerError::Device {
                hresult: 0,
                context: "marker window entity not found",
            });
        }
        // 既に子である entity の並べ替え（bevy の `place`）は範囲外の位置で panic するので、
        // 挿す前の子の数で切り詰める（超えれば末尾）。
        let index = child_index.min(world.get::<Children>(window).map_or(0, |c| c.len()));
        let owner = world
            .spawn((
                Name::new("emo-text-marker-surface"),
                Visual::default(),
                OwnSurface,
                compose,
                physical_arrangement(physical_size, physical_offset),
                HitTest::none(),
                ChildOf(window),
            ))
            .id();
        world.entity_mut(window).insert_child(index, owner);
        world.flush();
        Ok(MarkerSurface {
            owner,
            size: physical_size,
            offset: physical_offset,
            drawn: Vec::new(),
            scale: None,
            nodes: Vec::new(),
            compose,
            pictures: Rc::default(),
        })
    }

    /// `shown` の矢印を 1 つにつき 1 つの節へ `(at × k, 大きさ × k)` で記録し直し、当たりを合わせる
    /// （矢印が出ていれば入れ物の α・出ていなければ何も当たらない）。記録は `dc` で行う。
    /// 失敗は `error!` を残して `Err`（節と当たりは前のまま）。
    /// 文字の面と同じ上限（一辺・面積）を越える絵（入力で決まる失敗）は `error!` を残して描かず当たりにも入れず、
    /// 描けたことにする（同じ `shown` では描き直さない＝記録は 1 回）。
    pub fn draw<T: Interface>(
        &mut self,
        world: &mut World,
        dc: &T,
        shown: &[PlacedMarker],
        scale: &ScaleContract,
    ) -> Result<(), TextLayerError> {
        let dc = dc.as_interface::<ID2D1DeviceContext>();
        for m in shown.iter().filter(|m| !image_fits(m)) {
            tracing::error!(
                kind = ?m.kind,
                w = m.image.width,
                h = m.image.height,
                max_side = MAX_SURFACE_SIDE,
                max_area = MAX_SURFACE_AREA,
                "{ARROW_LIMIT_MESSAGE}"
            );
        }
        let contents = shown
            .iter()
            .filter(|m| image_fits(m))
            .map(|m| {
                let dest = marker_draw_rect(m, scale);
                let list = record_arrow(dc, &self.pictures.picture(dc, m, self.compose)?, &dest)?;
                Ok(VisualDrawContent::new_ex(
                    Aabb::new(
                        dest.left.floor(),
                        dest.top.floor(),
                        dest.right.ceil(),
                        dest.bottom.ceil(),
                    ),
                    list,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                ))
            })
            .collect::<Result<Vec<_>, TextLayerError>>()?;

        for node in self.nodes.drain(..) {
            world.despawn(node);
        }
        for content in contents {
            let node = world
                .spawn((
                    Name::new("emo-text-marker"),
                    Visual::default(),
                    content,
                    Arrangement::default(),
                    HitTest::none(),
                    ChildOf(self.owner),
                ))
                .id();
            self.nodes.push(node);
        }
        let hit = if self.nodes.is_empty() {
            HitTest::none()
        } else {
            HitTest::surface_alpha()
        };
        match world.get_mut::<HitTest>(self.owner) {
            Some(mut current) => {
                if *current != hit {
                    *current = hit;
                }
            }
            None => tracing::warn!(
                owner = ?self.owner,
                "印の持ち主に当たり判定が無い——矢印でクリックを受けられない"
            ),
        }
        world.flush();
        self.drawn = shown.to_vec();
        self.scale = Some(scale.scale);
        Ok(())
    }

    /// 最後に書けた矢印と拡大率が `shown`・`k` と同じか（同じなら書かない）。
    pub fn is_drawn(&self, shown: &[PlacedMarker], k: f32) -> bool {
        self.scale == Some(k) && self.drawn == shown
    }

    /// 点（窓のクライアント物理 px）が最後に書けた矢印のどれかの矩形の中で、持ち主の入れ物のその画素の
    /// α が 128 以上なら、その矢印の種類。読めなければ当たらない。
    pub fn hit(&self, world: &World, client_px: (f32, f32)) -> Option<MarkerKind> {
        let k = self.scale?;
        let (x, y) = (client_px.0 - self.offset.0, client_px.1 - self.offset.1);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (px, py) = (x.floor() as u32, y.floor() as u32);
        // 重なりは先の矢印を採る。描かなかった絵は除く。
        let kind = self
            .drawn
            .iter()
            .filter(|m| image_fits(m))
            .find(|m| {
                let inside = |p: u32, at: i64, len: u32| {
                    let (lo, hi) = marker_span(at, len, k);
                    lo.floor() <= p as f32 && (p as f32) < hi.ceil()
                };
                inside(px, m.at.0, m.image.width) && inside(py, m.at.1, m.image.height)
            })?
            .kind;
        matches!(surface_alpha_at(world, self.owner, px, py), AlphaRead::Alpha(a) if a >= 128)
            .then_some(kind)
    }

    /// 印の描画面の持ち主。
    pub fn owner(&self) -> Entity {
        self.owner
    }

    /// 位置・矢印・当たりを保って、面の物理寸だけを変える。
    pub(crate) fn set_size(&mut self, world: &mut World, size: (u32, u32)) {
        if let Some(mut arrangement) = world.get_mut::<Arrangement>(self.owner) {
            *arrangement = physical_arrangement(size, self.offset);
        }
        self.size = size;
    }

    /// 印の面の物理寸。
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// 出ている矢印の節（持ち主の子・出ている矢印と同じ順）。
    #[cfg(test)]
    pub(crate) fn nodes(&self) -> &[Entity] {
        &self.nodes
    }

    /// 印の面の画素の写しを積む（待たない）。まだ一度も合成されていなければ `Ok(None)`。
    pub fn begin_read_back(
        &self,
        world: &World,
    ) -> Result<Option<PendingReadBack>, TextLayerError> {
        begin_owner_read(world, self.owner)
    }

    /// 印の面の画素を待って読む（BGRA 密配列・テストだけ）。まだ合成していなければ `error!`＋`Err`。
    pub fn read_back(&self, world: &World) -> Result<Vec<u8>, TextLayerError> {
        read_owner(world, self.owner)
    }

    /// 片付け: 持ち主を矢印の節ごと消す（窓の `Children` からも外れる）。
    pub fn despawn(self, world: &mut World) {
        if !world.despawn(self.owner) {
            tracing::warn!(owner = ?self.owner, "印の持ち主の entity が既に居ない");
        }
    }
}

/// 矢印 1 つを、恒等の変換で物理 px の矩形 `dest` へ線形の補間で描く閉じた命令の列へ記録する。
fn record_arrow(
    dc: &ID2D1DeviceContext,
    bitmap: &ID2D1Bitmap1,
    dest: &RectF,
) -> Result<D2D1CommandList, TextLayerError> {
    // SAFETY: 生きている DC から命令の列を作るだけ。
    let list = unsafe { dc.CreateCommandList() }.map_err(device_err("CreateCommandList(矢印)"))?;
    // SAFETY: 的は直後の EndDraw の後に必ず外す。
    unsafe {
        dc.SetTarget(&list);
        dc.BeginDraw();
    }
    let shared = D2D1DeviceContext::from_ref(dc);
    shared.set_transform(&Matrix3x2::identity());
    shared.draw_bitmap(
        D2D1Bitmap1::from_ref(bitmap),
        Some(dest),
        1.0,
        D2D1_INTERPOLATION_MODE_LINEAR,
        None,
    );
    // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
    let end = unsafe { dc.EndDraw(None, None) }.ok();
    // SAFETY: 的を外すだけ。
    unsafe { dc.SetTarget(None::<&ID2D1Image>) };
    end.map_err(device_err("EndDraw(矢印)"))?;
    let list = D2D1CommandList::new(list);
    list.close().map_err(device_err("Close(矢印)"))?;
    Ok(list)
}

/// 上限を越える矢印の絵を描かなかったときの記録の文。
pub(crate) const ARROW_LIMIT_MESSAGE: &str =
    "矢印の絵の寸が上限を越える——描かず、出す矢印が変わるまで描き直さない";

/// 矢印の絵の寸が文字の面と同じ上限（一辺・面積）に収まるか（越える絵は描かない）。
fn image_fits(m: &PlacedMarker) -> bool {
    !over_surface_limit((m.image.width, m.image.height))
}

/// 矢印 1 つの 1 軸の物理 px の範囲（始まり, 終わり）＝`(at × k, (at + 寸) × k)`。描く矩形はそのまま、
/// 当たりと節の範囲は始まりを床・終わりを天井で画素へ取る（3 つが同じ式を通る）。`at` は `i32` の範囲
/// か広がり（`u32`）からの値なので、`i64` の足し算はあふれない。
fn marker_span(at: i64, len: u32, k: f32) -> (f32, f32) {
    (at as f32 * k, (at + i64::from(len)) as f32 * k)
}

/// 矢印を描く矩形（物理 px）。
fn marker_draw_rect(m: &PlacedMarker, scale: &ScaleContract) -> RectF {
    let k = scale.scale;
    let (left, right) = marker_span(m.at.0, m.image.width, k);
    let (top, bottom) = marker_span(m.at.1, m.image.height, k);
    RectF {
        left,
        top,
        right,
        bottom,
    }
}

/// 印の絵（矢印・行の中の印）を D2D のビットマップへ上げる（DC の DPI を与える・emo-present `display.rs` と同じ）。
/// 素材の色空間と合成の色空間の組から決まる直し（[`LeafTone`]）を通して返す（`dc` は描いている最中でないこと）。失敗は `error!` を残して `Err`。
pub(crate) fn marker_bitmap(
    dc: &ID2D1DeviceContext,
    image: &MarkerImage,
    mode: ComposeMode,
) -> Result<ID2D1Bitmap1, TextLayerError> {
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 || image.bgra.len() < w as usize * h as usize * 4 {
        tracing::error!(
            w,
            h,
            len = image.bgra.len(),
            "印の絵の寸とバイト列が合わない（描けない）"
        );
        return Err(TextLayerError::Device {
            hresult: 0,
            context: "marker image size mismatch",
        });
    }
    let (mut dpi_x, mut dpi_y) = (0.0f32, 0.0f32);
    // SAFETY: Windows API 境界。出の場所は生きている局所の 2 つ。
    unsafe { dc.GetDpi(&mut dpi_x, &mut dpi_y) };
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi_x,
        dpiY: dpi_y,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: ManuallyDrop::new(None::<ID2D1ColorContext>),
    };
    // SAFETY: バイト列は直前で `w × h × 4` 以上と確かめた（D2D は内容を複製する）。
    let source = unsafe {
        dc.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            Some(image.bgra.as_ptr() as *const _),
            w * 4,
            &props,
        )
    }
    .map_err(device_err("CreateBitmap(marker)"))?;
    match LeafTone::of_root(image.asset, mode) {
        LeafTone::AsIs => Ok(source),
        tone => toned_bitmap(dc, &source, tone, mode, (w, h), props),
    }
}

/// `source` に `tone` の効果を通した、合成の色空間の形式の絵。
fn toned_bitmap(
    dc: &ID2D1DeviceContext,
    source: &ID2D1Bitmap1,
    tone: LeafTone,
    mode: ComposeMode,
    (width, height): (u32, u32),
    mut props: D2D1_BITMAP_PROPERTIES1,
) -> Result<ID2D1Bitmap1, TextLayerError> {
    props.pixelFormat.format = intermediate_format(mode);
    props.bitmapOptions = D2D1_BITMAP_OPTIONS_TARGET;
    let image: &ID2D1Image = source;
    let toned = tone
        .image(dc, image)
        .map_err(device_err("LeafTone::image(marker)"))?;
    // SAFETY: 中身を渡さない（null）で作る。性質は呼び出しの間だけ生きる。
    let target = unsafe { dc.CreateBitmap(D2D_SIZE_U { width, height }, None, 0, &props) }
        .map_err(device_err("CreateBitmap(marker toned)"))?;
    // 8 ビットの的へも、効果の途中は f16 の精度で計算する。
    prepare_dc(dc, ComposeMode::F16);
    D2D1DeviceContext::from_ref(dc).set_transform(&Matrix3x2::identity());
    // SAFETY: 的は EndDraw の後に成否によらず外す。効果の出力は生きている。
    let end = unsafe {
        dc.SetTarget(&target);
        dc.BeginDraw();
        dc.Clear(None);
        dc.DrawImage(
            toned.as_interface::<ID2D1Image>(),
            None,
            None,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        let end = dc.EndDraw(None, None).ok();
        dc.SetTarget(None::<&ID2D1Image>);
        end
    };
    prepare_dc(dc, mode);
    end.map_err(device_err("EndDraw(marker toned)"))?;
    Ok(target)
}

#[cfg(test)]
#[path = "marker_surface_tests.rs"]
mod tests;
