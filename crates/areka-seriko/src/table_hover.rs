//! 再生表の hover の語: 引き金への写しと、どの面の当たり判定にも無い名前の `warn!`。

use std::collections::BTreeSet;

use areka_emo_compose::EmoWorld;
use areka_parsers::shell::HoverInterval;
use dola::TimeSpan;

use super::{AnimationTable, LapLength, LoopTrigger};
use crate::bind::DefaultBinds;

/// 1 回の形は単独の `runonce` と同じ引き金。ループの形は単独の `always` と同じく、コマを並べた後で周期から
/// 作る（`None`）。
pub(super) fn trigger(h: &HoverInterval) -> Option<LoopTrigger> {
    h.once.then_some(LoopTrigger::Runonce)
}

/// どのコマの最長の待ちも 0 のループの形（1 枚絵など）の引き金。どの時刻でも最後のコマを出すので周は終わらなくてよい。
/// 単独の `always` と違って合成が経過 0 の絵を描かないので、乗っている間だけ欄に置くために表へ採る。
pub(super) const STILL: LoopTrigger = LoopTrigger::Always {
    lap: LapLength::Fixed(TimeSpan::MAX),
    laps: None,
};

/// 全部の面の当たり判定の名前。
pub(super) fn collision_names(world: &EmoWorld) -> BTreeSet<Box<str>> {
    world
        .surface_ids()
        .filter_map(|id| world.surface(id))
        .flat_map(|master| &master.collisions)
        .map(|c| Box::from(c.name.as_str()))
        .collect()
}

impl AnimationTable {
    /// シェルの表を組み、hover の語の名前がどの面の当たり判定にも無ければ animation ごとに `warn!` を 1 回出す。
    ///
    /// バルーンの表は [`AnimationTable::from_world`] で組み、照合しない。
    pub fn from_shell_world(world: &EmoWorld) -> AnimationTable {
        let table = AnimationTable::from_world(world);
        table.warn_unknown_hover_regions();
        table
    }

    fn warn_unknown_hover_regions(&self) {
        for (&surface_id, anims) in &self.animations {
            for anim in anims {
                let Some(region) = anim.hover.as_deref() else {
                    continue;
                };
                if !self.collision_names.contains(region) {
                    tracing::warn!(
                        event = "hover_region_unknown",
                        surface_id,
                        animation_id = anim.id,
                        region,
                        "seriko table: hover の語の名前がどの面の当たり判定にも無い"
                    );
                }
            }
        }
    }

    /// 組 `group` の `bind` を持つ animation（着せ替えの鍵が組の番号と同じ・着せ替えが要る）がどの面にあるか。
    fn has_bind_animation(&self, group: u32) -> bool {
        self.animations.iter().any(|(&surface_id, anims)| {
            anims.iter().any(|a| {
                a.gate == group
                    && (a.needs_bind
                        || matches!(a.trigger, LoopTrigger::BindRandom { .. })
                        || self.is_pure_bind(surface_id, a.id))
            })
        })
    }

    /// hover の鍵の名前がどの面の当たり判定にも無いとき、組に当たる `bind` の animation がどの面にも無いときに、
    /// 組ごとに `warn!` を 1 回出す。シェルの定義を受けたときに 1 回だけ呼ぶ。
    pub(crate) fn check_hover_keys(&self, binds: &DefaultBinds) {
        for (scope, group, name) in binds.hover_keys() {
            if !self.collision_names.contains(name.as_str()) {
                tracing::warn!(
                    event = "hover_region_unknown",
                    scope,
                    group,
                    region = name.as_str(),
                    "seriko: hover の鍵の名前がどの面の当たり判定にも無い"
                );
            }
            if !self.has_bind_animation(group) {
                tracing::warn!(
                    event = "hover_bindgroup_without_bind_animation",
                    scope,
                    group,
                    "seriko: hover の鍵の組に当たる bind の animation がどの面にも無い"
                );
            }
        }
    }
}
