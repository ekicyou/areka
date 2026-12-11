//! 押し出された行の薄れの台帳（節の層）
//!
//! 薄れている途中の行の節を押し出しの順に持ち、送りの節の子の先頭へ並べ、押し出しの直前の位置へ据え直し、
//! 不透明度を書き、期限・全部の放し・戻った行の放しで消す。節の命令の列には触らない。

use bevy_ecs::prelude::*;
use dola::time::{TimePoint, TimeSpan};
use wintf::ecs::{Arrangement, DrawRangeIndependent, Offset, Visual};

use crate::scroll_fade::scroll_out_opacity;

/// 薄れている途中の 1 行。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FadingLine {
    pub entity: Entity,
    /// 押し出される前の行の番号（戻った行の放しに使う）。
    pub index: usize,
    /// 押し出しを起こした塊の先頭の字の序数。
    pub ordinal: usize,
    /// 押し出しの時刻（毎フレーム序数から引き直す）。
    pub pushed_at: TimePoint,
    pub length: TimeSpan,
    /// 押し出しの直前の送りの位置のベクトル（整数の物理ピクセル）。
    pub before: (i32, i32),
    /// 時刻を引けなかった（次の期限で外す）。
    untimed: bool,
    /// 最後に書いた不透明度のビット。
    written: Option<u32>,
}

impl FadingLine {
    /// 引き取る行を作る。
    pub(crate) fn new(
        entity: Entity,
        index: usize,
        ordinal: usize,
        pushed_at: TimePoint,
        length: TimeSpan,
        before: (i32, i32),
    ) -> Self {
        FadingLine {
            entity,
            index,
            ordinal,
            pushed_at,
            length,
            before,
            untimed: false,
            written: None,
        }
    }
}

/// 薄れている途中の行の台帳（押し出しの順）。
#[derive(Debug, Default)]
pub(crate) struct ScrollFades {
    lines: Vec<FadingLine>,
}

impl ScrollFades {
    pub(crate) fn len(&self) -> usize {
        self.lines.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// 台帳の行の序数（押し出しの順）。
    #[cfg(test)]
    pub(crate) fn ordinals(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().map(|line| line.ordinal)
    }

    /// 序数から時刻を引き直す（`None` の行は次の期限で外す）。
    pub(crate) fn retime(&mut self, at: impl Fn(usize) -> Option<TimePoint>) {
        for line in &mut self.lines {
            match at(line.ordinal) {
                Some(time) => {
                    line.pushed_at = time;
                    line.untimed = false;
                }
                None => line.untimed = true,
            }
        }
    }

    /// 全部の節を消して台帳を空にする。消した数を返す。
    pub(crate) fn drop_all(&mut self, world: &mut World) -> usize {
        self.release_where(world, |_| true)
    }

    /// 期限の来た行と時刻を引けない行を消す。消した数を返す。
    pub(crate) fn expire(&mut self, world: &mut World, frame_now: TimePoint) -> usize {
        self.release_where(world, |line| {
            line.untimed || scroll_out_opacity(frame_now, line.pushed_at, line.length).is_none()
        })
    }

    /// 番号が `drawn` に在る行を消す。消した数を返す。
    pub(crate) fn release_returned(&mut self, world: &mut World, drawn: &[usize]) -> usize {
        self.release_where(world, |line| drawn.contains(&line.index))
    }

    /// 押し出された節を引き取り、送りの節 `scroll` の子の先頭の側へ並べ替える。
    pub(crate) fn adopt(&mut self, world: &mut World, scroll: Entity, line: FadingLine) {
        let Ok(mut node) = world.get_entity_mut(line.entity) else {
            warn_missing(&line);
            return;
        };
        node.remove::<DrawRangeIndependent>();
        let position = self.lines.len();
        world.entity_mut(scroll).insert_child(position, line.entity);
        self.lines.push(line);
    }

    /// 各行の位置と不透明度を書く（`current` は今の送りの位置のベクトル）。
    pub(crate) fn place(&mut self, world: &mut World, current: (i32, i32), frame_now: TimePoint) {
        self.lines.retain_mut(|line| {
            let Ok(mut node) = world.get_entity_mut(line.entity) else {
                warn_missing(line);
                return false;
            };
            let offset = Offset {
                x: (line.before.0 - current.0) as f32,
                y: (line.before.1 - current.1) as f32,
            };
            match node.get::<Arrangement>() {
                Some(arrangement) if arrangement.offset == offset => {}
                Some(_) => {
                    if let Some(mut arrangement) = node.get_mut::<Arrangement>() {
                        arrangement.offset = offset;
                    }
                }
                None => {
                    node.insert(Arrangement {
                        offset,
                        ..Arrangement::default()
                    });
                }
            }
            if let Some(opacity) = scroll_out_opacity(frame_now, line.pushed_at, line.length)
                && line.written != Some(opacity.to_bits())
                && let Some(mut visual) = node.get_mut::<Visual>()
            {
                visual.opacity = opacity;
                line.written = Some(opacity.to_bits());
            }
            true
        });
        self.release_capacity_when_empty();
    }

    #[cfg(test)]
    pub(crate) fn capacity(&self) -> usize {
        self.lines.capacity()
    }

    fn release_where(
        &mut self,
        world: &mut World,
        mut gone: impl FnMut(&FadingLine) -> bool,
    ) -> usize {
        let mut despawned = 0;
        self.lines.retain(|line| {
            if !gone(line) {
                return true;
            }
            match world.get_entity_mut(line.entity) {
                Ok(node) => {
                    node.despawn();
                    despawned += 1;
                }
                Err(_) => warn_missing(line),
            }
            false
        });
        self.release_capacity_when_empty();
        despawned
    }

    fn release_capacity_when_empty(&mut self) {
        if self.lines.is_empty() {
            self.lines = Vec::new();
        }
    }
}

fn warn_missing(line: &FadingLine) {
    tracing::warn!(
        entity = ?line.entity,
        index = line.index,
        "薄れている途中の行の節が居ないため、台帳から外す"
    );
}
