//! # Hit Test System - ヒットテストAPI
//!
//! このモジュールは、画面座標からエンティティを特定するヒットテストシステムを提供します。
//!
//! ## 主要機能
//!
//! ### HitTestMode / HitTest コンポーネント
//! エンティティのヒットテスト動作を設定します。
//!
//! ### hit_test_entity
//! 単一エンティティのヒットテストを実行します。
//!
//! ### hit_test
//! ルート配下を走査してスクリーン座標でヒットテストを実行します。
//!
//! ### hit_test_in_window
//! ウィンドウクライアント座標でヒットテストを実行します。
//!
//! # 例
//!
//! ```rust,ignore
//! use wintf::ecs::layout::{hit_test, HitTest, HitTestMode};
//!
//! // ヒットテスト対象外として設定
//! commands.spawn((Arrangement::default(), HitTest::none()));
//!
//! // ルートからヒットテスト実行
//! if let Some(entity) = hit_test(world, root, PointF::new(100.0, 200.0)) {
//!     println!("Hit: {:?}", entity);
//! }
//! ```

use std::sync::Arc;
use std::sync::atomic::Ordering;

use bevy_ecs::prelude::*;
use tracing::{debug, error};

use super::hit_region::HitRegionMap;
use super::{Arrangement, D2DRect, D2DRectExt, GlobalArrangement};
use crate::ecs::WindowPos;
use crate::ecs::common::DepthFirstReversePostOrder;
use crate::ecs::graphics::visible_bounds;
use crate::ecs::types::PointF;
use crate::ecs::widget::bitmap_source::AlphaMask;
use crate::ecs::widget::brushes::Brushes;

// ============================================================================
// HitTestMode - ヒットテストモード
// ============================================================================

/// ヒットテストの動作モード
///
/// エンティティがマウスイベントにどう反応するかを定義します。
///
/// # 例
/// ```rust,ignore
/// use wintf::ecs::layout::{HitTest, HitTestMode};
///
/// // ヒットテスト対象外
/// let hit_test = HitTest { mode: HitTestMode::None };
///
/// // 矩形領域でヒットテスト（デフォルト）
/// let hit_test = HitTest::bounds();
///
/// // αマスクによるピクセル単位ヒットテスト
/// let hit_test = HitTest::alpha_mask();
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HitTestMode {
    /// ヒットテスト対象外（マウスイベントを透過）
    None,
    /// バウンディングボックス（GlobalArrangement.bounds）でヒットテスト
    #[default]
    Bounds,
    /// αマスクによるピクセル単位ヒットテスト
    AlphaMask,
    /// 名前付きヒット領域（矩形・多角形・カラーマップ）による部位判定
    NamedRegions,
    /// 描画面の入れ物の α（[`surface_alpha_at`](crate::ecs::surface_alpha_at)）。α < 128・外・読めないは当たらない
    SurfaceAlpha,
}

// ============================================================================
// HitTest コンポーネント
// ============================================================================

/// ヒットテスト設定コンポーネント
///
/// エンティティのヒットテスト動作を設定します。
/// このコンポーネントが付与されていない場合、デフォルトで `HitTestMode::Bounds` として扱われます。
///
/// # 例
/// ```rust,ignore
/// use wintf::ecs::layout::HitTest;
///
/// // ヒットテスト対象外として作成
/// commands.spawn((Arrangement::default(), HitTest::none()));
///
/// // 矩形領域でヒットテスト（デフォルト）
/// commands.spawn((Arrangement::default(), HitTest::bounds()));
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitTest {
    pub mode: HitTestMode,
}

impl HitTest {
    /// ヒットテスト対象外として作成
    pub fn none() -> Self {
        Self {
            mode: HitTestMode::None,
        }
    }

    /// バウンディングボックスでヒットテスト（デフォルト）
    pub fn bounds() -> Self {
        Self {
            mode: HitTestMode::Bounds,
        }
    }

    /// αマスクによるピクセル単位ヒットテスト
    pub fn alpha_mask() -> Self {
        Self {
            mode: HitTestMode::AlphaMask,
        }
    }

    /// 名前付きヒット領域によるヒットテスト
    pub fn named_regions() -> Self {
        Self {
            mode: HitTestMode::NamedRegions,
        }
    }

    /// 描画面の入れ物の α によるヒットテスト（実体は描画面の持ち主）
    pub fn surface_alpha() -> Self {
        Self {
            mode: HitTestMode::SurfaceAlpha,
        }
    }
}

// ============================================================================
// AlphaMaskResource - 汎用 αマスク CPU リソース
// ============================================================================

/// hit-test 用 αマスク CPU リソース（汎用供給口）
///
/// `BitmapSourceResource` 以外の供給者（例: emo-present の合成表示）が
/// `HitTestMode::AlphaMask` のヒットテストへ [`AlphaMask`] を渡すための
/// `Component`。`hit_test_entity_ex` の `AlphaMask` 分岐で
/// **最優先**に読まれ、不在時は従来どおり `BitmapSourceResource` → 矩形
/// フォールバックへ委ねる（既存挙動は完全後方互換）。
///
/// # 座標契約
/// マスクは合成の**原寸**（native px）で、`GlobalArrangement.bounds` は表示の
/// **物理寸**（原寸 × 拡大率 k）である。bounds 相対の比例写像がその ÷k を 1 度だけ与え、
/// 任意 DPI でクリック座標が一致する。
///
/// # 命名
/// wintf の CPU リソース命名規約（`XxxResource`・`BitmapSourceResource` 等）に準拠。
///
/// # 内部表現
/// マスクは `Arc<AlphaMask>` で保持する。供給側（合成結果の所有者）が同一マスクを
/// 参照カウント増だけで渡せるようにするためで（[`set_shared`](Self::set_shared)）、
/// 公開シグネチャと観測可能な挙動は値保持だった頃と同一である（[`set`](Self::set) は
/// 値を受け取り `Arc::new` で包み、[`mask`](Self::mask) は `Option<&AlphaMask>` を返す）。
/// 読み手は `hit_test` 内の `alpha_mask_hit`（`World::get` の同期 pull）のみで
/// `Changed`／`Added` 依存はリポジトリ全体に存在しないため、内部表現の変更は
/// 変更検知の下流へも影響しない。
#[derive(Component, Debug, Clone, Default)]
pub struct AlphaMaskResource {
    mask: Option<Arc<AlphaMask>>,
}

impl AlphaMaskResource {
    /// 空（マスク未設定）の `AlphaMaskResource` を作成
    pub fn new() -> Self {
        Self { mask: None }
    }

    /// αマスクを設定（表示所有者が合成結果から更新）
    pub fn set(&mut self, mask: AlphaMask) {
        self.mask = Some(Arc::new(mask));
    }

    /// 共有αマスクを設定（供給は参照カウント増のみ・複製なし）
    ///
    /// [`set`](Self::set) と観測結果は同一だが、呼び出し側が既に `Arc` で持っている
    /// マスクをそのまま渡せる。表示バッファと当たり判定マスクを同一の確保で共有し、
    /// 毎コマ適用でのマスク複製を無くすための口。
    pub fn set_shared(&mut self, mask: Arc<AlphaMask>) {
        self.mask = Some(mask);
    }

    /// αマスクへの参照を取得（未設定なら `None`）
    pub fn mask(&self) -> Option<&AlphaMask> {
        self.mask.as_deref()
    }
}

// ============================================================================
// alpha_mask_hit - AlphaMask 読み取り + 座標変換 + 判定の共有ヘルパ
// ============================================================================

/// `HitTestMode::AlphaMask` 分岐の αマスク読み取り・座標変換・判定を
/// `hit_test_entity_ex` の分岐から読む純粋ヘルパ。
///
/// # 読み取り優先順位
/// 1. [`AlphaMaskResource`]（最優先・汎用供給口）
/// 2. `BitmapSourceResource::alpha_mask()`（既存経路・後方互換）
/// 3. どちらも供給しない／マスク未生成 → 矩形フォールバック（bounds 内は常にヒット）
///
/// # 前提
/// 呼び出し側で bounds 内判定（早期リターン）済みであること。本ヘルパは bounds 相対
/// 比例→マスク座標変換のみを行い、変換ロジックは従来と同一（emo-present では
/// bounds＝物理寸・マスク＝原寸ゆえ、この比例写像が ÷k を 1 度だけ与える）。
///
/// # Returns
/// - `true`: 当該座標のマスクピクセルがヒット（α ≧ 128）／フォールバック（供給者不在）
/// - `false`: 当該座標のマスクピクセルが透明（α < 128）
fn alpha_mask_hit(world: &World, entity: Entity, bounds: &D2DRect, point: PointF) -> bool {
    use crate::ecs::widget::bitmap_source::BitmapSourceResource;

    // AlphaMaskResource を最優先で読み、無ければ BitmapSourceResource の αマスクへ委ねる。
    // どちらも供給しない場合は矩形フォールバック（従来挙動）。
    let mask = world
        .get::<AlphaMaskResource>(entity)
        .and_then(|r| r.mask())
        .or_else(|| {
            world
                .get::<BitmapSourceResource>(entity)
                .and_then(|r| r.alpha_mask())
        });

    let Some(alpha_mask) = mask else {
        return true;
    };

    let bounds_width = bounds.right - bounds.left;
    let bounds_height = bounds.bottom - bounds.top;

    if bounds_width <= 0.0 || bounds_height <= 0.0 {
        return true; // サイズが0以下の場合はフォールバック
    }

    let rel_x = (point.x - bounds.left) / bounds_width;
    let rel_y = (point.y - bounds.top) / bounds_height;

    // マスク座標に変換（切り捨て、範囲チェックは is_hit 内で行う）
    let mask_x = (rel_x * alpha_mask.width() as f32) as u32;
    let mask_y = (rel_y * alpha_mask.height() as f32) as u32;

    alpha_mask.is_hit(mask_x, mask_y)
}

// ============================================================================
// surface_alpha_hits - SurfaceAlpha の判定
// ============================================================================

/// 描画面の持ち主の左上（余白を含まない）から数えた物理ピクセル (x, y) が当たるか（[`surface_alpha_at`](crate::ecs::surface_alpha_at) の α が 128 以上）。
///
/// 持ち主の [`SurfaceInsets`](crate::ecs::SurfaceInsets) の余白の中は、負か持ち主の大きさを越える座標で引く。
/// α < 128・面の外・読めないは当たらない。読めない間は持ち主ごとに最初の 1 回だけ `error!` を残し、
/// 読めたら（外も含む）印を戻す。印は持ち主の `SurfaceGraphics` に置く（部品が無ければ毎回残す）。クリックの透過と当たりの名前の解決が同じ 1 画素を同じ規則で読むための口。
pub fn surface_alpha_hits(world: &World, owner: Entity, x: i32, y: i32) -> bool {
    use crate::ecs::graphics::{AlphaRead, SurfaceGraphics, SurfaceInsets, surface_alpha_at};

    let insets = world.get::<SurfaceInsets>(owner).copied();
    let insets = insets.unwrap_or_default().0;
    let on_surface = |v: i32, inset: i32| u32::try_from(i64::from(v) + i64::from(inset));
    let (Ok(x), Ok(y)) = (on_surface(x, insets.left), on_surface(y, insets.top)) else {
        return false;
    };

    let read = surface_alpha_at(world, owner, x, y);
    let reported = world
        .get::<SurfaceGraphics>(owner)
        .map(|s| &s.alpha_unreadable_reported);
    if read == AlphaRead::Unreadable {
        if !reported.is_some_and(|r| r.swap(true, Ordering::Relaxed)) {
            error!(
                entity = %crate::ecs::graphics::format_entity_name(
                    owner,
                    world.get::<bevy_ecs::name::Name>(owner)
                ),
                "[hit_test] surface alpha unreadable, no hit"
            );
        }
        return false;
    }
    if let Some(r) = reported {
        r.store(false, Ordering::Relaxed);
    }
    matches!(read, AlphaRead::Alpha(a) if a >= 128)
}

// ============================================================================
// hit_test_entity - 単一エンティティヒットテスト
// ============================================================================

/// 単一エンティティのヒットテスト
///
/// 指定エンティティのみを判定対象とします（子孫は走査しません）。
/// 判定の規則は `hit_test_entity_ex` が正本で、その答えが「外れ」でなければヒット。
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `entity`: 判定対象エンティティ
/// - `point`: スクリーン座標（物理ピクセル）
///
/// # Returns
/// - `true`: ヒット
/// - `false`: ヒットしない、または GlobalArrangement がない
pub fn hit_test_entity(world: &World, entity: Entity, point: PointF) -> bool {
    !matches!(hit_test_entity_ex(world, entity, point), RegionHit::Miss)
}

// ============================================================================
// HitTestResult - 拡張ヒットテスト結果
// ============================================================================

/// 拡張ヒットテスト結果
///
/// ヒットしたエンティティと、名前付きリージョン（NamedRegions モード時）を含む。
#[derive(Debug, Clone)]
pub struct HitTestResult {
    /// ヒットしたエンティティ
    pub entity: Entity,
    /// ヒットした領域名（`NamedRegions` モード時のみ、`None` は無名ヒット）
    pub region: Option<std::sync::Arc<str>>,
}

// ============================================================================
// RegionHit - 内部判定結果
// ============================================================================

/// hit_test_entity_ex の内部返値
#[derive(Debug)]
pub(crate) enum RegionHit {
    /// エンティティにヒットしなかった
    Miss,
    /// エンティティにヒットした（リージョン名は Option）
    Hit(Option<std::sync::Arc<str>>),
}

// ============================================================================
// hit_test_entity_ex - 単一エンティティ拡張ヒットテスト
// ============================================================================

/// 単一エンティティの拡張ヒットテスト
///
/// 当たり判定の規則の正本。`NamedRegions` モード時にリージョン名も返す。
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `entity`: 判定対象エンティティ
/// - `point`: スクリーン座標（物理ピクセル）
///
/// # Returns
/// - `RegionHit::Hit(Some(name))`: 名前付き領域にヒット
/// - `RegionHit::Hit(None)`: エンティティにヒット（無名）
/// - `RegionHit::Miss`: ヒットしない
pub(crate) fn hit_test_entity_ex(world: &World, entity: Entity, point: PointF) -> RegionHit {
    let mode = world
        .get::<HitTest>(entity)
        .map(|h| h.mode)
        .unwrap_or(HitTestMode::Bounds);

    if mode == HitTestMode::None {
        return RegionHit::Miss;
    }

    let Some(global) = world.get::<GlobalArrangement>(entity) else {
        return RegionHit::Miss;
    };

    let shown = if mode == HitTestMode::SurfaceAlpha {
        visible_bounds(global, world.get(entity))
    } else {
        global.bounds
    };
    if !shown.contains(point.x, point.y) {
        return RegionHit::Miss;
    }

    match mode {
        HitTestMode::None => unreachable!(),
        HitTestMode::Bounds => {
            // Opacity * Brushes.foreground.a の合成α値が ALPHA_THRESHOLD 未満なら透明と判定
            // AlphaMask の ALPHA_THRESHOLD (128/255 ≈ 0.502) と同一基準
            const ALPHA_THRESHOLD: f32 = 128.0 / 255.0;

            let opacity = world
                .get::<crate::ecs::graphics::Visual>(entity)
                .map(|v| v.clamped_opacity())
                .unwrap_or(1.0);

            let foreground_a = world
                .get::<Brushes>(entity)
                .map(Brushes::foreground_color)
                .unwrap_or_else(|| Brushes::default().foreground_color())
                .a;

            let composite_alpha = opacity * foreground_a;
            if composite_alpha < ALPHA_THRESHOLD {
                RegionHit::Miss
            } else {
                RegionHit::Hit(None)
            }
        }
        HitTestMode::AlphaMask => {
            if alpha_mask_hit(world, entity, &global.bounds, point) {
                RegionHit::Hit(None)
            } else {
                RegionHit::Miss
            }
        }
        HitTestMode::SurfaceAlpha => {
            let x = (point.x - global.bounds.left).floor() as i32;
            let y = (point.y - global.bounds.top).floor() as i32;
            if surface_alpha_hits(world, entity, x, y) {
                RegionHit::Hit(None)
            } else {
                RegionHit::Miss
            }
        }
        HitTestMode::NamedRegions => {
            // αマスクは見ない（矩形の中なら当たり・領域の名前は表から引く）
            let Some(region_map) = world.get::<HitRegionMap>(entity) else {
                // HitRegionMap 不在時は Bounds フォールバック。&World しか持たず印を書けないので debug!
                debug!(
                    entity = ?entity,
                    "NamedRegions モードですが HitRegionMap がありません。Bounds にフォールバックします"
                );
                return RegionHit::Hit(None);
            };

            let bounds = &global.bounds;
            let bounds_width = bounds.right - bounds.left;
            let bounds_height = bounds.bottom - bounds.top;

            if bounds_width <= 0.0 || bounds_height <= 0.0 {
                return RegionHit::Hit(None);
            }

            let rel_x = (point.x - bounds.left) / bounds_width;
            let rel_y = (point.y - bounds.top) / bounds_height;

            // Arrangement.size を取得（DIPサイズ）
            // Arrangement がない場合は bounds サイズをフォールバック値として使用
            let entity_size =
                world
                    .get::<Arrangement>(entity)
                    .map(|a| a.size)
                    .unwrap_or(super::Size {
                        width: bounds_width,
                        height: bounds_height,
                    });

            RegionHit::Hit(region_map.region_at(rel_x, rel_y, &entity_size).cloned())
        }
    }
}

// ============================================================================
// hit_test - ツリー走査ヒットテスト
// ============================================================================

/// 指定ルートエンティティ配下でスクリーン座標によるヒットテストを実行
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `root`: 検索ルートエンティティ（LayoutRoot, Window, 任意のサブツリー）
/// - `screen_point`: スクリーン座標（物理ピクセル）
///
/// # Returns
/// - `Some(Entity)`: ヒットした最前面エンティティ
/// - `None`: ヒットなし
///
/// # Algorithm
/// 深さ優先・逆順・後順走査で最前面エンティティを優先。`Visual.is_visible` が `false` の部分木は引かない
pub fn hit_test(world: &World, root: Entity, screen_point: PointF) -> Option<Entity> {
    hit_test_ex(world, root, screen_point).map(|r| r.entity)
}

// ============================================================================
// hit_test_in_window - ウィンドウ座標ヒットテスト
// ============================================================================

/// 指定Window内でクライアント座標によるヒットテストを実行
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `window`: Window エンティティ（WindowPos を持つ）
/// - `client_point`: ウィンドウクライアント座標（物理ピクセル）
///
/// # Returns
/// - `Some(Entity)`: ヒットした最前面エンティティ
/// - `None`: ヒットなしまたは WindowPos が存在しない
pub fn hit_test_in_window(world: &World, window: Entity, client_point: PointF) -> Option<Entity> {
    hit_test_in_window_ex(world, window, client_point).map(|r| r.entity)
}

// ============================================================================
// hit_test_ex - ツリー走査拡張ヒットテスト
// ============================================================================

/// 指定ルートエンティティ配下でスクリーン座標による拡張ヒットテストを実行
///
/// 走査の正本。`hit_test` はこの結果のエンティティだけを返す。
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `root`: 検索ルートエンティティ
/// - `screen_point`: スクリーン座標（物理ピクセル）
///
/// # Returns
/// - `Some(HitTestResult)`: ヒットした最前面エンティティと領域名
/// - `None`: ヒットなし
pub fn hit_test_ex(world: &World, root: Entity, screen_point: PointF) -> Option<HitTestResult> {
    // クリック透過の判定から毎フレーム呼ばれるので、走査の積み場をスレッドごとに使い回す
    // （入れ子で呼ばれたときは空の積み場を取るだけで、結果は変わらない）。
    thread_local! {
        static STACK: std::cell::Cell<Vec<(Entity, bool)>> = const { std::cell::Cell::new(Vec::new()) };
    }
    let mut traversal = DepthFirstReversePostOrder::with_stack(root, STACK.take());
    let mut hit = None;
    // 見えない Visual は部分木ごと描かれないので、子の当たりも引かない。
    let shown = |e: Entity| {
        world
            .get::<crate::ecs::graphics::Visual>(e)
            .is_none_or(|v| v.is_visible)
    };
    while let Some(entity) = traversal.next_where(world, shown) {
        if let RegionHit::Hit(region) = hit_test_entity_ex(world, entity, screen_point) {
            hit = Some(HitTestResult { entity, region });
            break;
        }
    }
    STACK.set(traversal.into_stack());
    hit
}

// ============================================================================
// hit_test_in_window_ex - ウィンドウ座標拡張ヒットテスト
// ============================================================================

/// 指定Window内でクライアント座標による拡張ヒットテストを実行
///
/// # Arguments
/// - `world`: ECS World 参照
/// - `window`: Window エンティティ（WindowPos を持つ）
/// - `client_point`: ウィンドウクライアント座標（物理ピクセル）
///
/// # Returns
/// - `Some(HitTestResult)`: ヒットした最前面エンティティと領域名
/// - `None`: ヒットなしまたは WindowPos が存在しない
pub fn hit_test_in_window_ex(
    world: &World,
    window: Entity,
    client_point: PointF,
) -> Option<HitTestResult> {
    let window_pos = world.get::<WindowPos>(window)?;
    let position = window_pos.position?;

    // クライアント座標 + ウィンドウ位置 = スクリーン座標。生成時の既定（CW_USEDEFAULT）は
    // 位置が未確定なので足さない（window_proc の `screen_point` と同じ規則）
    let (dx, dy) = if position.x == crate::bindings::CW_USEDEFAULT {
        (0.0, 0.0)
    } else {
        (position.x as f32, position.y as f32)
    };
    let screen_point = PointF::new(client_point.x + dx, client_point.y + dy);

    hit_test_ex(world, window, screen_point)
}

// ============================================================================
// テスト
// ============================================================================

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_ex;

/// `AlphaMaskResource::set_shared` の檻
#[cfg(test)]
#[path = "hit_test_shared_mask_tests.rs"]
mod shared_mask_tests;

#[cfg(test)]
mod surface_alpha_tests;
