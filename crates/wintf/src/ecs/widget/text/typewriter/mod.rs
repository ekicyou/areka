//! Typewriter コンポーネント定義
//!
//! - Typewriter: ウィジェット論理コンポーネント（永続、スタイル設定）
//! - TypewriterTalk: 1回のトーク論理情報（入れ替えると次のトーク・外すと絵を消す）
//! - TypewriterLayoutCache: 描画リソース（システムが自動生成）

use crate::ecs::Visual;
use crate::ecs::graphics::GraphicsCommandList;
use crate::ecs::widget::text::typewriter_ir::{
    TimelineItem, TypewriterEventKind, TypewriterTimeline, TypewriterToken,
};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::world::DeferredWorld;
use dola::{TimeDelta, TimePoint, TimeSpan};
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;

pub use crate::ecs::widget::text::label::TextDirection;

// ============================================================
// Typewriter - ウィジェット論理コンポーネント（永続）
// ============================================================

/// ウィジェット論理コンポーネント（永続）
/// 外すと命令の列を空にして絵を消し、`TypewriterLayoutCache` も外す。
/// メモリ戦略: SparseSet（動的追加/削除）
///
/// 色は`Brushes`コンポーネントで指定します。
/// ```ignore
/// world.spawn((
///     Typewriter {
///         font_family: "メイリオ".to_string(),
///         font_size: 18.0,
///         direction: TextDirection::HorizontalLeftToRight,
///         default_char_wait: 0.15,
///     },
///     Brushes::with_colors(fg_color, bg_color),
/// ));
/// ```
#[derive(Component)]
#[component(
    storage = "SparseSet",
    on_add = on_typewriter_add,
    on_remove = on_typewriter_talk_remove
)]
pub struct Typewriter {
    // === スタイル設定（Label互換） ===
    pub font_family: String,
    pub font_size: f32,
    pub direction: TextDirection,

    // === デフォルト設定 ===
    /// デフォルト文字間ウェイト（秒）
    pub default_char_wait: f64,
}

impl Default for Typewriter {
    fn default() -> Self {
        Self {
            font_family: "メイリオ".to_string(),
            font_size: 16.0,
            direction: TextDirection::default(),
            default_char_wait: 0.05, // 50ms
        }
    }
}

/// Typewriter追加時のフック: VisualコンポーネントとTypewriterTalk（空）を自動挿入
fn on_typewriter_add(mut world: DeferredWorld, hook: HookContext) {
    let entity = hook.entity;
    let needs_visual = world.get::<Visual>(entity).is_none();
    let needs_talk = world.get::<TypewriterTalk>(entity).is_none();

    if needs_visual || needs_talk {
        let mut cmds = world.commands();
        let mut entity_cmds = cmds.entity(entity);

        if needs_visual {
            entity_cmds.insert(Visual::default());
        }
        if needs_talk {
            // 空のトークを登録（背景描画のため）
            entity_cmds.insert(TypewriterTalk::new(vec![], TimePoint::ZERO));
        }
    }
}

// ============================================================
// TypewriterTalk - 1回のトーク論理情報
// ============================================================

/// 再生状態
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TypewriterState {
    #[default]
    Playing,
    Paused,
    Completed,
}

/// 1回のトーク論理情報
/// 完了しても残る（`Completed` の状態で最後の表示を保つ）。`Typewriter` を付けると空のトークが入る。
/// 入れ直すと次のトークになり、`TypewriterLayoutCache` を外して作り直させる。
/// 外すと命令の列を空にして絵を消し、`TypewriterLayoutCache` も外す。
/// メモリ戦略: SparseSet（動的追加/削除）
///
/// COMリソース（TextLayout）は TypewriterLayoutCache が保持。
/// このコンポーネントは論理情報のみを保持する。
#[derive(Component, Clone)]
#[component(
    storage = "SparseSet",
    on_insert = on_typewriter_talk_insert,
    on_remove = on_typewriter_talk_remove
)]
pub struct TypewriterTalk {
    /// Stage 1 IR トークン列
    tokens: Vec<TypewriterToken>,

    // === 再生状態 ===
    state: TypewriterState,
    /// 再生開始時刻
    start_time: TimePoint,
    /// 一時停止時の経過時間（開始より前に止めたら負）
    paused_elapsed: TimeDelta,
    /// 現在の表示クラスタ数
    visible_cluster_count: u32,
    /// 進行度（0.0〜1.0）
    progress: f32,
    /// 次に処理するタイムライン項目インデックス
    next_item_index: usize,
}

impl TypewriterTalk {
    /// トークン列と開始時刻から TypewriterTalk を生成
    pub fn new(tokens: Vec<TypewriterToken>, start_time: TimePoint) -> Self {
        Self {
            tokens,
            state: TypewriterState::Playing,
            start_time,
            paused_elapsed: TimeDelta::ZERO,
            visible_cluster_count: 0,
            progress: 0.0,
            next_item_index: 0,
        }
    }

    // === 操作 API ===

    /// 一時停止
    pub fn pause(&mut self, current_time: TimePoint) {
        if self.state == TypewriterState::Playing {
            self.paused_elapsed = current_time - self.start_time;
            self.state = TypewriterState::Paused;
        }
    }

    /// 再開
    pub fn resume(&mut self, current_time: TimePoint) {
        if self.state == TypewriterState::Paused {
            self.start_time = current_time - self.paused_elapsed;
            self.state = TypewriterState::Playing;
            // 進める係より後の係から再開されると、この tick では次の期限を誰も預けない。
            crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::REARM);
        }
    }

    /// 全文即時表示（一時停止中でも完了へ進める）
    ///
    /// 時間表の残り（文字・待ち・知らせ）をその場で全部進めて `Completed` にし、
    /// 残っていた知らせ（末尾の `Complete` など）を返す。返した知らせは
    /// [`deliver_typewriter_events`](crate::ecs::widget::text::deliver_typewriter_events) で届ける。
    /// 完了済みなら何もせず空を返す。
    pub fn skip(
        &mut self,
        timeline: &TypewriterTimeline,
    ) -> Vec<(bevy_ecs::entity::Entity, TypewriterEventKind)> {
        if self.state == TypewriterState::Completed {
            return Vec::new();
        }
        self.state = TypewriterState::Playing;
        // 描く係より後の係で飛ばされても、全文の描き直しを次の tick で拾わせる。
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::REARM);
        self.advance(timeline.end(), timeline)
    }

    // === 状態取得 ===

    /// トークン列を取得
    pub fn tokens(&self) -> &[TypewriterToken] {
        &self.tokens
    }

    /// 再生状態を取得
    pub fn state(&self) -> TypewriterState {
        self.state
    }

    /// 進行度を取得 (0.0〜1.0)
    pub fn progress(&self) -> f32 {
        self.progress
    }

    /// 表示クラスタ数を取得
    pub fn visible_cluster_count(&self) -> u32 {
        self.visible_cluster_count
    }

    /// 完了しているかどうか
    pub fn is_completed(&self) -> bool {
        self.state == TypewriterState::Completed
    }

    /// 開始時刻を取得
    pub fn start_time(&self) -> TimePoint {
        self.start_time
    }

    /// 次に時間表が進む時刻（再生中でない・残りが無いなら None）
    pub fn next_due(&self, timeline: &TypewriterTimeline) -> Option<TimePoint> {
        if self.state != TypewriterState::Playing {
            return None;
        }
        let offset = match timeline.items.get(self.next_item_index)? {
            TimelineItem::Glyph { show_at, .. } => *show_at,
            TimelineItem::Wait { start_at, duration } => *start_at + *duration,
            TimelineItem::FireEvent { fire_at, .. } => *fire_at,
        };
        Some(self.start_time + offset)
    }

    // === 内部更新（TypewriterLayoutCache と連携） ===

    /// 現在時刻に基づいて状態を更新
    ///
    /// # Arguments
    /// * `current_time` - 現在時刻
    /// * `timeline` - Stage 2 IR タイムライン（LayoutCache から取得）
    ///
    /// # Returns
    /// 発火すべきイベントのリスト（開始より前の刻みでは何も進めず空）
    pub fn update(
        &mut self,
        current_time: TimePoint,
        timeline: &TypewriterTimeline,
    ) -> Vec<(bevy_ecs::entity::Entity, TypewriterEventKind)> {
        if self.state != TypewriterState::Playing {
            return Vec::new();
        }
        let Some(elapsed) = current_time.span_since(self.start_time) else {
            return Vec::new();
        };
        self.advance(elapsed, timeline)
    }

    /// 経過時間 `elapsed` まで時間表を進め、発火すべきイベントを返す
    fn advance(
        &mut self,
        elapsed: TimeSpan,
        timeline: &TypewriterTimeline,
    ) -> Vec<(bevy_ecs::entity::Entity, TypewriterEventKind)> {
        let mut events_to_fire = Vec::new();

        while self.next_item_index < timeline.items.len() {
            let item = &timeline.items[self.next_item_index];
            match item {
                TimelineItem::Glyph { show_at, .. } => {
                    if elapsed >= *show_at {
                        self.visible_cluster_count += 1;
                        self.next_item_index += 1;
                    } else {
                        break;
                    }
                }
                TimelineItem::Wait { start_at, duration } => {
                    if elapsed >= *start_at + *duration {
                        self.next_item_index += 1;
                    } else {
                        break;
                    }
                }
                TimelineItem::FireEvent {
                    target,
                    event,
                    fire_at,
                } => {
                    if elapsed >= *fire_at {
                        events_to_fire.push((*target, event.clone()));
                        self.next_item_index += 1;
                    } else {
                        break;
                    }
                }
            }
        }

        if timeline.total_cluster_count > 0 {
            self.progress = self.visible_cluster_count as f32 / timeline.total_cluster_count as f32;
        } else {
            self.progress = 1.0;
        }

        // 時間表の項目を最後まで進めたら Completed（最後の文字の後ろの待ち・知らせも済ませてから）
        if self.next_item_index >= timeline.items.len() {
            self.state = TypewriterState::Completed;
        }

        events_to_fire
    }
}

/// トークを入れるたびに控えを外し、次の `Draw` で新しいトークの控えを作らせる（初めてなら外す物が無い）。
fn on_typewriter_talk_insert(mut world: DeferredWorld, hook: HookContext) {
    crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::REARM);
    world
        .commands()
        .entity(hook.entity)
        .try_remove::<TypewriterLayoutCache>();
}

/// `TypewriterTalk` か `Typewriter` を外したら絵を消す（`Changed` で描き直させる）。
/// 控えは `try_remove` なので消すときも安全。
fn on_typewriter_talk_remove(mut world: DeferredWorld, hook: HookContext) {
    if let Some(mut cmd_list) = world.get_mut::<GraphicsCommandList>(hook.entity) {
        cmd_list.set_if_neq(GraphicsCommandList::empty());
    }
    world
        .commands()
        .entity(hook.entity)
        .try_remove::<TypewriterLayoutCache>();
}

// ============================================================
// TypewriterLayoutCache - 描画リソース（システムが自動生成）
// ============================================================

/// Typewriter 描画リソースキャッシュ
///
/// 控えの無いトークに対して描画システムが自動生成する（トークを入れ直す・外す・`Typewriter` が変わる・外す・`Arrangement` が変わると外れる）。
/// COMリソース（IDWriteTextLayout）と Stage 2 IR を保持。
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct TypewriterLayoutCache {
    /// TextLayout（描画に使用）
    text_layout: IDWriteTextLayout,
    /// Stage 2 IR タイムライン
    timeline: TypewriterTimeline,
}

// SAFETY: TypewriterLayoutCache は `IDWriteTextLayout` を持つ。
// 作る: UI スレッド（Draw の `init_typewriter_layout`。`single_threaded_schedules` が 13 本のスケジュールを
// SingleThreadedExecutor で UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（Draw の `draw_typewriters`
// と Update の `update_typewriters`。どちらも `par_iter`／`ComputeTaskPool` へ仕事を出さない）。
// 捨てる: UI スレッド（Draw の `invalidate_typewriter_layout_on_arrangement_change`、`Typewriter`／`TypewriterTalk`
// の hook `on_typewriter_talk_insert`／`on_typewriter_talk_remove` が commands で外すか、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for TypewriterLayoutCache {}
// SAFETY: 共有の参照 `&TypewriterLayoutCache` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for TypewriterLayoutCache {}

impl TypewriterLayoutCache {
    /// 新規作成
    pub fn new(text_layout: IDWriteTextLayout, timeline: TypewriterTimeline) -> Self {
        Self {
            text_layout,
            timeline,
        }
    }

    /// TextLayout参照
    pub fn text_layout(&self) -> &IDWriteTextLayout {
        &self.text_layout
    }

    /// タイムライン参照
    pub fn timeline(&self) -> &TypewriterTimeline {
        &self.timeline
    }
}

impl std::fmt::Debug for TypewriterLayoutCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TypewriterLayoutCache")
            .field("timeline", &self.timeline)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
