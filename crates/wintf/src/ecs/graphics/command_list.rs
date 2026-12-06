use bevy_ecs::component::Component;
use windows::Win32::Graphics::Direct2D::ID2D1CommandList;

/// Direct2D描画命令リスト
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GraphicsCommandList {
    command_list: Option<ID2D1CommandList>,
}

impl GraphicsCommandList {
    /// 新しいCommandListコンポーネントを作成
    pub fn new(command_list: ID2D1CommandList) -> Self {
        Self {
            command_list: Some(command_list),
        }
    }

    /// 空のCommandListコンポーネントを作成
    pub fn empty() -> Self {
        Self { command_list: None }
    }

    /// CommandListへの参照を取得
    pub fn command_list(&self) -> Option<&ID2D1CommandList> {
        self.command_list.as_ref()
    }
}

// SAFETY: GraphicsCommandList は `ID2D1CommandList` を持つ。
// 作る: UI スレッド（Draw の `draw_rectangles`・`draw_labels`・`draw_typewriters`・`draw_typewriter_backgrounds`・
// `draw_bitmap_sources` が `GraphicsCore` の装置で記録して commands で入れる。`single_threaded_schedules` が 13 本の
// スケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（PreRenderSurface の `sync_surface_owner_parts`・
// `mark_dirty_surfaces`・`deferred_surface_creation_system`・`cleanup_surface_on_commandlist_removed`・`update_draw_trees`、
// RenderSurface の `render_surface`、Composition の `visual_hierarchy_sync_system`、hook の `on_visual_add`）。
// 捨てる: UI スレッド（GraphicsSetup の `invalidate_dependent_components` が commands で外すか、hook の `on_rectangle_remove`・
// `on_label_remove`・`on_typewriter_talk_remove`・`on_bitmap_source_remove` が空の列へ替えるか、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 命令の列は MULTI_THREADED の工場（`create_d2d_factory`）の `CreateDevice` で作った装置の資源で、D2D が工場の中で
// 呼び出しを直列化するので、どのスレッドから同時に呼んでもよい。
unsafe impl Send for GraphicsCommandList {}
// SAFETY: 共有の参照 `&GraphicsCommandList` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、MULTI_THREADED の工場が直列化するので同時の読みも安全。
unsafe impl Sync for GraphicsCommandList {}
