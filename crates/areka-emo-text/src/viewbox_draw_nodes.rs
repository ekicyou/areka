//! 送りの節と行の節を、差があるときだけ書いて同期する部品。
//!
//! 送りの節（区画の描画面の持ち主の子）の位置と、その子の行の節の集まり・中身・描く範囲に依らない宣言の印を、
//! 行の集まり（行の番号の昇順）と送りの位置から合わせる。鍵が前と同じ行には何も書かない。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COMPOSITE_MODE_SOURCE_OVER;
use windows::Win32::Graphics::Direct2D::{
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1CommandList,
};
use wintf::ecs::{Arrangement, DrawRangeIndependent, HitTest, Offset, Visual, VisualDrawContent};
use wintf::numerics::Aabb;

use crate::TextLayerError;
use crate::viewbox::{LineKey, LineSpec, PxRect};

/// 1 行を記録した答え（閉じた命令の列と、描く範囲に依らない宣言の真偽）。
pub(crate) struct RecordedLine {
    pub list: ID2D1CommandList,
    pub range_independent: bool,
}

/// 1 回の同期で書いた数（どれも 0 で `moved` が偽なら部品を 1 つも書いていない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SyncOutcome {
    pub recorded: usize,
    pub spawned: usize,
    pub despawned: usize,
    pub moved: bool,
}

/// 送りの節と行の節の同期の状態（行の番号ごとの節と、最後に書いた鍵・送りの位置）。
pub(crate) struct LineNodes {
    scroll: Entity,
    nodes: BTreeMap<usize, (Entity, Option<LineKey>)>,
    offset: (i32, i32),
    /// 消える行の番号の作業用の入れ物（回ごとに作らず使い回す）。
    gone: Vec<usize>,
}

impl LineNodes {
    /// 送りの節 `scroll`（位置 (0, 0) で作られたもの）の子を同期する部品を作る。
    pub(crate) fn new(scroll: Entity) -> Self {
        LineNodes {
            scroll,
            nodes: BTreeMap::new(),
            offset: (0, 0),
            gone: Vec::new(),
        }
    }

    /// 送りの節。
    pub(crate) fn scroll(&self) -> Entity {
        self.scroll
    }

    /// 送りの節の位置を `scroll_offset` に、子の集まりを `lines`（行の番号の昇順）に合わせる。
    ///
    /// 鍵の違う行と新しい行だけ `record` を呼ぶ。`record` が失敗したら、その回の残りを書かず、
    /// 覚えた鍵を全部忘れて失敗を返す（次の回で全部の行を記録し直す）。
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        scroll_offset: (i32, i32),
        lines: &[LineSpec],
        record: &mut dyn FnMut(usize) -> Result<RecordedLine, TextLayerError>,
    ) -> Result<SyncOutcome, TextLayerError> {
        let mut outcome = SyncOutcome::default();
        let mut gone = std::mem::take(&mut self.gone);
        gone.clear();
        gone.extend(
            self.nodes
                .keys()
                .copied()
                .filter(|index| !lines.iter().any(|line| line.index == *index)),
        );
        for index in &gone {
            if let Some((entity, _)) = self.nodes.remove(index) {
                world.despawn(entity);
                outcome.despawned += 1;
            }
        }
        self.gone = gone;
        for line in lines {
            if let Some((_, Some(key))) = self.nodes.get(&line.index)
                && *key == line.key
            {
                continue;
            }
            let recorded = match record(line.index) {
                Ok(recorded) => recorded,
                Err(err) => {
                    self.forget();
                    return Err(err);
                }
            };
            outcome.recorded += 1;
            let content = VisualDrawContent::new_ex(
                aabb(line.range),
                recorded.list,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            let entity = match self.nodes.get(&line.index) {
                Some((entity, _)) => {
                    world.entity_mut(*entity).insert(content);
                    *entity
                }
                None => {
                    let entity = world
                        .spawn((
                            Name::new("emo-text-line"),
                            Visual::default(),
                            content,
                            Arrangement::default(),
                            HitTest::none(),
                        ))
                        .id();
                    let position = self.nodes.range(..line.index).count();
                    world.entity_mut(self.scroll).insert_child(position, entity);
                    outcome.spawned += 1;
                    entity
                }
            };
            let mut node = world.entity_mut(entity);
            if recorded.range_independent {
                if !node.contains::<DrawRangeIndependent>() {
                    node.insert(DrawRangeIndependent);
                }
            } else {
                node.remove::<DrawRangeIndependent>();
            }
            self.nodes
                .insert(line.index, (entity, Some(line.key.clone())));
        }
        if scroll_offset != self.offset {
            let offset = Offset {
                x: scroll_offset.0 as f32,
                y: scroll_offset.1 as f32,
            };
            let mut scroll = world.entity_mut(self.scroll);
            match scroll.get_mut::<Arrangement>() {
                Some(mut arrangement) => arrangement.offset = offset,
                None => {
                    scroll.insert(Arrangement {
                        offset,
                        ..Arrangement::default()
                    });
                }
            }
            self.offset = scroll_offset;
            outcome.moved = true;
        }
        world.flush();
        Ok(outcome)
    }

    /// 覚えた鍵を全部忘れる（次の回で全部の行を記録し直す。節は残す）。
    ///
    /// 装置の替わり・記録の失敗の後・既定の書式や印の見た目の替わりで呼ぶ。
    pub(crate) fn forget(&mut self) {
        for (_, key) in self.nodes.values_mut() {
            *key = None;
        }
    }
}

fn aabb(range: PxRect) -> Aabb {
    Aabb::new(
        range.left as f32,
        range.top as f32,
        range.right as f32,
        range.bottom as f32,
    )
}
