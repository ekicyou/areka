use bevy_ecs::prelude::*;
use std::collections::HashMap;
use taffy::TaffyError;
use taffy::prelude::*;

/// taffyのStyle
#[derive(Component, Debug, Clone, PartialEq, Default)]
#[repr(transparent)]
pub struct TaffyStyle(pub(crate) Style);

// SAFETY: TaffyStyle は taffy 0.13 の `Style` を持ち、その `CompactLength`（calc 式用の `*const ()` のタグ付きポインタ）が
// 自動で Send にならない。
// 作る: UI スレッド（Layout の `build_taffy_styles_system` が commands で入れて書き換える。`single_threaded_schedules` が
// 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（Layout の `build_taffy_styles_system` と、
// 写しを木へ渡す `sync_taffy_tree_system`。ほかの係は変化と有無で絞るだけ。どれも `par_iter`／`ComputeTaskPool` へ仕事を出さない）。
// 捨てる: UI スレッド（`build_taffy_styles_system` が commands で外すか、実体の despawn か、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: `TaffyStyle::new` は公開なので calc の値も入りうるが、wintf が使う `TaffyTree<()>` は calc のポインタを一度も読まない
// （`resolve_calc_value` は 0 を返すだけ）。ポインタの先に触れないので、スレッドをまたいでも安全。
unsafe impl Send for TaffyStyle {}
// SAFETY: 共有の参照 `&TaffyStyle` を持つのは UI スレッドの Layout の係だけ（上と同じスケジュールの固定）で、calc のポインタの先は誰も読まないので同時の読みも安全。
unsafe impl Sync for TaffyStyle {}

impl TaffyStyle {
    pub fn new(style: Style) -> Self {
        Self(style)
    }

    /// テスト用: 内部Styleへの参照を取得
    pub fn style(&self) -> &Style {
        &self.0
    }
}

/// レイアウト計算結果
#[derive(Component, Debug, Clone, PartialEq, Copy, Default)]
#[repr(transparent)]
pub struct TaffyComputedLayout(pub(crate) Layout);

impl From<Layout> for TaffyComputedLayout {
    fn from(layout: Layout) -> Self {
        Self(layout)
    }
}

/// Taffyレイアウトエンジンとエンティティマッピングを管理するリソース
#[derive(Resource)]
pub struct TaffyLayoutResource {
    /// Taffyレイアウトツリー
    tree: TaffyTree<()>,
    /// Entity → NodeId マッピング
    entity_to_node: HashMap<Entity, NodeId>,
}

// SAFETY: TaffyLayoutResource は `TaffyTree<()>` を持ち、その節の taffy 0.13 の `Style` の `CompactLength`（calc 式用の
// `*const ()` のタグ付きポインタ）が自動で Send にならない。
// 作る: UI スレッド（`EcsWorld::new` が資源として入れる。World は UI スレッドの `WinApp` が `Rc<RefCell<EcsWorld>>` で持つ）。
// 使う: 同じ UI スレッドの係だけ（Layout の `sync_taffy_tree_system`・`compute_taffy_layout_system`・`cleanup_removed_entities_system`。
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定し、どれも `par_iter`／`ComputeTaskPool` へ仕事を出さない）。
// 捨てる: UI スレッド（UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: `TaffyTree<()>` は calc のポインタを一度も読まない（`resolve_calc_value` は 0 を返すだけ）ので、スレッドをまたいでも安全。
unsafe impl Send for TaffyLayoutResource {}
// SAFETY: 共有の参照 `&TaffyLayoutResource` を持つのは UI スレッドの Layout の係だけ（上と同じスケジュールの固定）で、calc のポインタの先は誰も読まないので同時の読みも安全。
unsafe impl Sync for TaffyLayoutResource {}

impl Default for TaffyLayoutResource {
    fn default() -> Self {
        Self {
            tree: TaffyTree::new(),
            entity_to_node: HashMap::new(),
        }
    }
}

impl TaffyLayoutResource {
    /// 新しいレイアウトノードを作成し、エンティティとマッピングする
    pub fn create_node(&mut self, entity: Entity) -> Result<NodeId, TaffyError> {
        let node_id = self.tree.new_leaf(Style::default())?;
        self.entity_to_node.insert(entity, node_id);
        Ok(node_id)
    }

    /// エンティティに対応するレイアウトノードを削除する
    ///
    /// 木から先に消し、消せたときだけ対応を消す（失敗しても対応の無い節を残さない）。
    pub fn remove_node(&mut self, entity: Entity) -> Result<(), TaffyError> {
        if let Some(&node_id) = self.entity_to_node.get(&entity) {
            self.tree.remove(node_id)?;
            self.entity_to_node.remove(&entity);
        }
        Ok(())
    }

    /// エンティティに対応するNodeIdを取得
    pub fn get_node(&self, entity: Entity) -> Option<NodeId> {
        self.entity_to_node.get(&entity).copied()
    }

    /// Taffyツリーへの参照を取得
    pub fn taffy(&self) -> &TaffyTree<()> {
        &self.tree
    }

    /// Taffyツリーへの可変参照を取得
    pub fn taffy_mut(&mut self) -> &mut TaffyTree<()> {
        &mut self.tree
    }
}
