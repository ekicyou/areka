//! 表の option の写し（排他の相手・`shared-index` の pattern 番号の列）。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::EmoWorld;
use areka_parsers::shell::{AnimationOptions, Pattern};

use crate::table::{AnimationTable, LoopAnimation, LoopTrigger};

/// 1 本の animation の option の写し。書いていない animation は既定（すべて `None`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoopOptions {
    /// `exclusive` を書いたときの相手。
    pub exclusive: Option<ExclusiveTargets>,
    /// `shared-index` のとき、`frames` と同じ並びの pattern 番号。
    pub shared_patterns: Option<Box<[u32]>>,
}

/// 排他の相手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExclusiveTargets {
    /// 並びなし: 同じ面の、着せ替えの animation でないすべて。
    AllButBinds,
    /// 並びに書いた animation の ID。
    Listed(Box<[u32]>),
}

/// 読み手の option を、pattern 番号の昇順に並べた `patterns`（コマと 1 対 1）と一緒に写す。
pub(crate) fn loop_options(options: &AnimationOptions, patterns: &[&Pattern]) -> LoopOptions {
    LoopOptions {
        exclusive: options.exclusive.as_ref().map(|e| match &e.targets {
            None => ExclusiveTargets::AllButBinds,
            Some(ids) => ExclusiveTargets::Listed(ids.clone()),
        }),
        shared_patterns: options
            .shared_index
            .then(|| patterns.iter().map(|p| p.index).collect()),
    }
}

impl AnimationTable {
    /// 面 `surface_id` の `exclusive` が排他のアニメーションで、`other` がその相手か（自分は相手にしない）。
    ///
    /// 呼び出しで再生が付きうるので、純 `bind` は並びに書かれても相手にしない。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "排他の門が呼ぶまで試験だけが使う")
    )]
    pub(crate) fn excludes(
        &self,
        surface_id: u32,
        exclusive: &LoopAnimation,
        other: &LoopAnimation,
    ) -> bool {
        if other.id == exclusive.id || self.is_pure_bind(surface_id, other.id) {
            return false;
        }
        match &exclusive.options.exclusive {
            None => false,
            Some(ExclusiveTargets::AllButBinds) => {
                !(other.needs_bind || matches!(other.trigger, LoopTrigger::BindRandom { .. }))
            }
            Some(ExclusiveTargets::Listed(ids)) => ids.contains(&other.id),
        }
    }
}

/// 部品になりうる面の animation の `exclusive` を、(面, animation) ごとに 1 件の `warn!` にする（部品の中では
/// 働かせない）。
pub(crate) fn log_part_exclusive(
    world: &EmoWorld,
    table: &BTreeMap<u32, Vec<LoopAnimation>>,
    parts: &BTreeSet<u32>,
) {
    for &surface_id in parts {
        let (Some(adopted), Some(master)) = (table.get(&surface_id), world.surface(surface_id))
        else {
            continue;
        };
        for a in adopted.iter().filter(|a| a.options.exclusive.is_some()) {
            let Some(line) = (master.animations.iter())
                .find(|m| m.id == a.id)
                .and_then(|m| m.options.exclusive.as_ref())
                .map(|e| &e.line)
            else {
                continue;
            };
            tracing::warn!(
                surface_id,
                animation_id = a.id,
                heading = line.heading.as_str(),
                text = line.text.as_str(),
                "seriko table: 部品の中では exclusive を働かせない"
            );
        }
    }
}

#[cfg(test)]
#[path = "table_options_tests.rs"]
mod tests;
