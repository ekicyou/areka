//! 送りの節と行の節を、差があるときだけ書いて同期する部品。
//!
//! 送りの節（区画の描画面の持ち主の子）の位置と、その子の行の節の集まり・中身・描く範囲に依らない宣言の印を、
//! 行の集まり（行の番号の昇順）と送りの位置から合わせる。鍵が前と同じ行には何も書かない。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use dola::time::TimePoint;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::{Arrangement, DrawRangeIndependent, HitTest, Offset, Visual, VisualDrawContent};
use wintf::numerics::Aabb;

use crate::TextLayerError;
use crate::bindings::{D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR};
use crate::scroll_fade::{ScrollOutFrame, push_cause};
use crate::viewbox::{LineKey, LineSpec, PxRect, block_axis_vector};

use super::scroll_fade::{FadingLine, ScrollFades};

/// 1 行を記録した答え（閉じた命令の列・描く範囲・描く範囲に依らない宣言の真偽）。
pub(crate) struct RecordedLine {
    pub list: D2D1CommandList,
    /// 行の範囲と、動いている字の描かれうる所の和（行の範囲と同じ座標）。
    pub content: PxRect,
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

/// 送りの節と行の節の同期の状態（行の番号ごとの節と、最後に書いた鍵・定位置の行の範囲・送りの位置）。
pub(crate) struct LineNodes {
    scroll: Entity,
    nodes: BTreeMap<usize, (Entity, Option<LineKey>, PxRect)>,
    offset: (i32, i32),
    /// 送りの位置に足す余白の左と上。
    margin: (i32, i32),
    /// 消える行の番号の作業用の入れ物（回ごとに作らず使い回す）。
    gone: Vec<usize>,
    /// 押し出されて薄れている途中の行（送りの節の子の先頭に並ぶ）。
    fades: ScrollFades,
    /// 次の `sync` で使う 1 フレームの入力。
    pending: Option<ScrollOutFrame>,
}

impl LineNodes {
    /// 送りの節 `scroll`（位置 (0, 0) で作られたもの）の子を同期する部品を作る。
    pub(crate) fn new(scroll: Entity) -> Self {
        LineNodes {
            scroll,
            nodes: BTreeMap::new(),
            offset: (0, 0),
            margin: (0, 0),
            gone: Vec::new(),
            fades: ScrollFades::default(),
            pending: None,
        }
    }

    /// 送りの節。
    pub(crate) fn scroll(&self) -> Entity {
        self.scroll
    }

    /// 次の `sync` から、送りの節を余白の左と上だけずらして置く。
    pub(crate) fn set_margin(&mut self, left_top: (u32, u32)) {
        self.margin = (left_top.0 as i32, left_top.1 as i32);
    }

    /// 次の `sync` で使う 1 フレームの入力を入れる（`sync` が取り出す）。
    pub(crate) fn set_scroll_out(&mut self, frame: ScrollOutFrame) {
        self.pending = Some(frame);
    }

    /// 台帳の行の時刻を序数から引き直す。
    pub(crate) fn retime_fades(&mut self, at: impl Fn(usize) -> Option<TimePoint>) {
        self.fades.retime(at);
    }

    /// 台帳の行の序数（押し出しの順）。
    #[cfg(test)]
    pub(crate) fn fade_ordinals(&self) -> impl Iterator<Item = usize> + '_ {
        self.fades.ordinals()
    }

    /// 薄れている途中の行があるか。
    pub(crate) fn is_fading(&self) -> bool {
        !self.fades.is_empty()
    }

    /// 送りの節の位置を `scroll_offset` ＋余白の左と上に、子の集まりを「薄れている行（押し出しの順）→ `lines`（行の番号の昇順）」に合わせる。
    ///
    /// 入力が入っていれば、描く行の集まりから外れた節のうち押し出された行を消さずに台帳へ引き取る。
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
        let frame = self.pending.take();
        if let Some(frame) = &frame {
            if frame.drop_all {
                outcome.despawned += self.fades.drop_all(world);
            }
            outcome.despawned += self.fades.expire(world, frame.frame_now);
        }
        let mut gone = std::mem::take(&mut self.gone);
        gone.clear();
        gone.extend(
            self.nodes
                .keys()
                .copied()
                .filter(|index| !lines.iter().any(|line| line.index == *index)),
        );
        for index in &gone {
            let Some((entity, _, range)) = self.nodes.remove(index) else {
                continue;
            };
            match frame
                .as_ref()
                .and_then(|frame| pushed(frame, entity, *index, range))
            {
                Some(line) => self.fades.adopt(world, self.scroll, line),
                None => {
                    world.despawn(entity);
                    outcome.despawned += 1;
                }
            }
        }
        if frame.is_some() {
            gone.clear();
            gone.extend(lines.iter().map(|line| line.index));
            outcome.despawned += self.fades.release_returned(world, &gone);
        }
        self.gone = gone;
        for line in lines {
            if let Some((_, Some(key), range)) = self.nodes.get_mut(&line.index)
                && *key == line.key
            {
                *range = line.range;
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
                aabb(recorded.content),
                recorded.list,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            let entity = match self.nodes.get(&line.index) {
                Some((entity, _, _)) => {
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
                    let position = self.fades.len() + self.nodes.range(..line.index).count();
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
                .insert(line.index, (entity, Some(line.key.clone()), line.range));
        }
        let position = (
            scroll_offset.0 + self.margin.0,
            scroll_offset.1 + self.margin.1,
        );
        if position != self.offset {
            let offset = Offset {
                x: position.0 as f32,
                y: position.1 as f32,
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
            self.offset = position;
            outcome.moved = true;
        }
        if let Some(frame) = &frame {
            self.fades.place(world, scroll_offset, frame.frame_now);
        }
        world.flush();
        Ok(outcome)
    }

    /// 覚えた鍵を全部忘れる（次の回で全部の行を記録し直す。節は残す）。
    ///
    /// 装置の替わり・記録の失敗の後・既定の書式や印の見た目の替わりで呼ぶ。
    pub(crate) fn forget(&mut self) {
        for (_, key, _) in self.nodes.values_mut() {
            *key = None;
        }
    }
}

/// 描く集まりから外れた行 `index` が押し出された行なら、台帳の行を作る（見える窓の先頭より前の行だけ）。
fn pushed(
    frame: &ScrollOutFrame,
    entity: Entity,
    index: usize,
    range: PxRect,
) -> Option<FadingLine> {
    let permit = frame.push.as_ref()?;
    if index >= permit.first_visible_line {
        return None;
    }
    let (step, before) = push_cause(range, frame.mode, frame.size, permit)?;
    let step = &permit.steps[step];
    Some(FadingLine::new(
        entity,
        index,
        step.ordinal,
        step.at,
        permit.length,
        block_axis_vector(frame.mode, before),
    ))
}

fn aabb(range: PxRect) -> Aabb {
    Aabb::new(
        range.left as f32,
        range.top as f32,
        range.right as f32,
        range.bottom as f32,
    )
}
