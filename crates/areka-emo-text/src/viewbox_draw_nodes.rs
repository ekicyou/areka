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
use crate::actor::Margin;
use crate::bindings::{D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR};
use crate::scroll_fade::{ScrollOutFrame, push_cause};
use crate::viewbox::{LineKey, LineSpec, PxRect, block_axis_vector};

use super::pictures::PictureHold;
use super::scroll_fade::{FadingLine, ScrollFades};

/// 1 行を記録した答え（閉じた命令の列・描く範囲・描く範囲に依らない宣言の真偽）。
pub(crate) struct RecordedLine {
    pub list: D2D1CommandList,
    /// 落ち着いた字の範囲（行の範囲か、文字の領域の縁で切った所）と、動いている字の描かれうる所の和（行の範囲と同じ座標）。
    pub content: PxRect,
    pub range_independent: bool,
    /// 命令の列が参照する絵の札。
    pub holds: Vec<PictureHold>,
}

/// 節の命令の列が参照する絵の札（読まない。列が替わるか節が消えるまで、絵を使用中に保つ）。
#[derive(Component)]
pub(crate) struct LinePictures(#[expect(dead_code)] pub(super) Vec<PictureHold>);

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
    /// 面の余白（送りの位置に左と上を足す）。
    margin: Margin,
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
            margin: Margin::default(),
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
    pub(crate) fn set_margin(&mut self, margin: Margin) {
        self.margin = margin;
    }

    /// 次の `sync` で使う 1 フレームの入力を入れる（`sync` が取り出す）。
    pub(crate) fn set_scroll_out(&mut self, frame: ScrollOutFrame) {
        self.pending = Some(frame);
    }

    /// 次の `sync` で使う 1 フレームの入力。
    #[cfg(test)]
    pub(crate) fn scroll_out(&self) -> Option<&ScrollOutFrame> {
        self.pending.as_ref()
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
    /// 入力が入っていれば、描く行の集まりから外れた節のうち押し出された行を消さずに台帳へ引き取る
    /// （台帳の位置で切り抜きが変わる行だけ、引き取った後に 1 度記録し直す）。
    /// 鍵の違う行と新しい行だけ `record` を呼ぶ。`record` が失敗したら、その回の残りを書かず、
    /// 覚えた鍵を全部忘れて失敗を返す（次の回で全部の行を記録し直す）。
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        scroll_offset: (i32, i32),
        lines: &[LineSpec],
        record: &mut dyn FnMut(&LineSpec) -> Result<RecordedLine, TextLayerError>,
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
            let Some((entity, key, range)) = self.nodes.remove(index) else {
                continue;
            };
            let adopted = frame
                .as_ref()
                .and_then(|frame| Some((frame, pushed(frame, entity, *index, range)?)));
            let Some((frame, line)) = adopted else {
                world.despawn(entity);
                outcome.despawned += 1;
                continue;
            };
            let recut = (self.margin != Margin::default())
                .then_some(key)
                .flatten()
                .and_then(|key| recut(key, range, frame.size, &line));
            self.fades.adopt(world, self.scroll, line);
            if let Some(spec) = recut {
                let recorded = match record(&spec) {
                    Ok(recorded) => recorded,
                    Err(err) => {
                        self.forget();
                        return Err(err);
                    }
                };
                outcome.recorded += 1;
                if let Ok(mut node) = world.get_entity_mut(entity) {
                    node.insert(draw_content(recorded));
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
                // 等しい鍵も取り替える（前の台詞の字の並びを持ち続けない）。
                *key = line.key.clone();
                *range = line.range;
                continue;
            }
            let recorded = match record(line) {
                Ok(recorded) => recorded,
                Err(err) => {
                    self.forget();
                    return Err(err);
                }
            };
            outcome.recorded += 1;
            let range_independent = recorded.range_independent;
            let content = draw_content(recorded);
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
            if range_independent {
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
            scroll_offset.0 + self.margin.left as i32,
            scroll_offset.1 + self.margin.top as i32,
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
        self.forget_where(|_| true);
    }

    /// 条件に合う行の鍵だけを忘れる（次の回でその行を記録し直す。節は残す）。
    pub(crate) fn forget_where(&mut self, stale: impl Fn(&LineKey) -> bool) {
        for (_, key, _) in self.nodes.values_mut() {
            key.take_if(|key| stale(key));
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

/// 台帳の行 `line` の、最後に描いた鍵 `key` のまま切り抜きだけを台帳の位置に合わせた記録の入力（切り抜きが変わらなければ `None`）。
fn recut(key: LineKey, range: PxRect, region: (u32, u32), line: &FadingLine) -> Option<LineSpec> {
    let mut spec = LineSpec {
        index: line.index,
        key,
        range,
    };
    let drawn = spec.settled_range();
    spec.cut_to(region, line.before);
    (spec.settled_range() != drawn).then_some(spec)
}

/// 命令の列と札（いつも 1 回の挿入で一緒に替える）。
fn draw_content(recorded: RecordedLine) -> (VisualDrawContent, LinePictures) {
    let content = VisualDrawContent::new_ex(
        aabb(recorded.content),
        recorded.list,
        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        D2D1_COMPOSITE_MODE_SOURCE_OVER,
    );
    (content, LinePictures(recorded.holds))
}

fn aabb(range: PxRect) -> Aabb {
    Aabb::new(
        range.left as f32,
        range.top as f32,
        range.right as f32,
        range.bottom as f32,
    )
}
