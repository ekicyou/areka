//! ECS の中の記録の長さを 60 秒ごとに `[mem]` 行で出す数え上げ（target `wintf::mem`・既定 OFF）。
//!
//! ```text
//! [mem] kind=window t_ms=60012 entities=812 archetypes=97 removed_total=1534 removed_kinds=6 removed_max=1201 removed_max_id=212 removed_max_component=my_crate::Marker
//! ```
//!
//! `removed_*` は bevy の除去の記録（`World::removed_components()`）の長さ。
//! `removed_kinds` は記録を 1 件以上持つ部品の種類の数。
//! `removed_max_component` は wintf の機能 `mem-names` が無いと bevy の伏せ字になる（`removed_max_id` は常に出る）。

use std::time::{Duration, Instant};

use bevy_ecs::world::World;
use tracing::error;

/// 観測チャネル（`RUST_LOG` の target）。
pub const MEM_TARGET: &str = "wintf::mem";

/// 窓の長さ（ms・壁時計）。
pub const MEM_DIAG_WINDOW_MS: u64 = 60_000;

/// 観測チャネルが点いているか（前置ガード）。
#[inline]
pub fn is_enabled() -> bool {
    tracing::enabled!(target: MEM_TARGET, tracing::Level::DEBUG)
}

/// 点いているときだけ時刻を取り、窓が閉じていれば 1 行出す。
#[inline]
pub fn emit_if_enabled(diag: &mut MemDiag, world: &World, now: impl FnOnce() -> Instant) {
    if is_enabled() {
        diag.maybe_emit(world, now());
    }
}

/// World の数え上げ 1 回分。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemCounts {
    pub entities: u64,
    pub archetypes: u64,
    pub removed_total: u64,
    pub removed_kinds: u64,
    pub removed_max: u64,
    /// 最も長い記録の部品の `ComponentId` の番号（記録が無ければ `-`）。
    pub removed_max_id: String,
    pub removed_max_component: String,
}

impl MemCounts {
    /// World を走査して数える。
    pub fn read(world: &World) -> Self {
        let mut counts = Self {
            entities: u64::from(world.entities().len()),
            archetypes: world.archetypes().len() as u64,
            removed_max_id: "-".to_string(),
            removed_max_component: "-".to_string(),
            ..Self::default()
        };
        let mut max_id = None;
        for (id, messages) in world.removed_components().iter() {
            let len = messages.len() as u64;
            if len == 0 {
                continue;
            }
            counts.removed_total += len;
            counts.removed_kinds += 1;
            if len > counts.removed_max {
                counts.removed_max = len;
                max_id = Some(*id);
            }
        }
        if let Some(id) = max_id {
            counts.removed_max_id = id.index().to_string();
            counts.removed_max_component = match world.components().get_name(id) {
                Some(name) => sanitize(&name.to_string()),
                None => {
                    error!(target: MEM_TARGET, ?id, "mem 観測: 除去の記録の部品の名前を引けない");
                    format!("{id:?}")
                }
            };
        }
        counts
    }
}

/// 1 行を空白で欄に割るので、名前の空白と `<>,` を `_` に替える。
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_whitespace() || matches!(c, '<' | '>' | ',') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// `[mem]` 行を 1 本組む（欄の名前と順はここが権威）。
pub fn format_line(t_ms: u64, c: &MemCounts) -> String {
    format!(
        "[mem] kind=window t_ms={t_ms} entities={} archetypes={} removed_total={} removed_kinds={} removed_max={} removed_max_id={} removed_max_component={}",
        c.entities,
        c.archetypes,
        c.removed_total,
        c.removed_kinds,
        c.removed_max,
        c.removed_max_id,
        c.removed_max_component
    )
}

/// 60 秒窓（`EcsWorld` が 1 つ持つ）。最初の呼び出しで窓を開く。
#[derive(Debug, Default)]
pub struct MemDiag {
    start: Option<Instant>,
}

impl MemDiag {
    /// 窓が閉じていれば World を数えて 1 行出す。
    pub fn maybe_emit(&mut self, world: &World, now: Instant) {
        let start = *self.start.get_or_insert(now);
        let elapsed = now.saturating_duration_since(start);
        if elapsed < Duration::from_millis(MEM_DIAG_WINDOW_MS) {
            return;
        }
        self.start = Some(now);
        let line = format_line(elapsed.as_millis() as u64, &MemCounts::read(world));
        tracing::debug!(target: MEM_TARGET, "{line}");
    }
}

#[cfg(test)]
#[path = "mem_diag_tests.rs"]
mod tests;
