//! 動く絵の上限の覚えた値の読み（起動の前）と書き（App の範囲の書き手の席の記憶）。

use std::path::Path;

use areka_emo_atlas::{AnimationLimits, LimitKind, parse_limit};
use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, IntegerEntry, MAX_INTEGER_ENTRY, SettingId, SettingValue};
use areka_session::boot_resolve::read_app_values;
use areka_session::ghost_session::ghost_seats::app_scope_writer_seat;
use areka_sylphya::persist::PersistScope;
use areka_sylphya::{PersistKey, WriteOutcome};
use bevy_ecs::world::World;

use super::model::{MAX_FRAMES, MAX_PIXELS, MAX_TOTAL_PIXELS};
use super::{Answer, SettingsChangeSender, SettingsWritten, seat_kvs};
use crate::write_queue::Job;

pub(super) const KINDS: [LimitKind; 3] =
    [LimitKind::Frames, LimitKind::Pixels, LimitKind::TotalPixels];

fn persist_key(kind: LimitKind) -> PersistKey {
    match kind {
        LimitKind::Frames => PersistKey::AnimatedImageMaxFrames,
        LimitKind::Pixels => PersistKey::AnimatedImageMaxPixels,
        LimitKind::TotalPixels => PersistKey::AnimatedImageMaxTotalPixels,
    }
}

pub(super) fn setting_id(kind: LimitKind) -> SettingId {
    match kind {
        LimitKind::Frames => MAX_FRAMES,
        LimitKind::Pixels => MAX_PIXELS,
        LimitKind::TotalPixels => MAX_TOTAL_PIXELS,
    }
}

/// App の範囲から覚えた上限を 3 つ読む（`KINDS` の順・読めない値と欄に出せない 11 桁以上は warn を残して `None`）。
pub(crate) fn read_remembered(app_profile_dir: &Path) -> [Option<u64>; 3] {
    let keys = KINDS.map(persist_key);
    let values = read_app_values(app_profile_dir, &keys);
    std::array::from_fn(|i| {
        let text = values[i].as_deref()?;
        let parsed = parse_limit(text).filter(|&n| n <= MAX_INTEGER_ENTRY);
        if parsed.is_none() {
            tracing::warn!(
                event = "animation_limit_memory_unreadable",
                key = keys[i].to_canonical_key().as_str(),
                value = text,
                "[settings] 覚えた動く絵の上限が 1〜9999999999 の整数でないので、覚えていないものとして扱います"
            );
        }
        parsed
    })
}

/// 起動の前に覚えた上限を読み、上限の解き方へ渡す（1 回だけ）。
pub(crate) fn load_at_boot(app_profile_dir: &Path) {
    for (kind, value) in KINDS.into_iter().zip(read_remembered(app_profile_dir)) {
        AnimationLimits::set_remembered(kind, value);
    }
}

/// App の範囲の書き手の席の記憶へ 1 項目を書く仕事を作る。
///
/// 書き手の席が無ければ warn を残して `None`（呼び手は書かずにその番号を受けたことにする）。
pub(crate) fn write_job(
    world: &World,
    seat: GhostSeatId,
    kind: LimitKind,
    value: u64,
    serial: Option<EditSerial>,
    done: SettingsChangeSender,
) -> Option<Job> {
    let kvs = app_scope_writer_seat(world).and_then(|writer| seat_kvs(world, writer));
    let item = setting_id(kind);
    let Some(kvs) = kvs else {
        tracing::warn!(
            event = "setting_write_unavailable",
            item = item.0,
            value,
            "[settings] App の範囲の記憶の書き手の席が無いので、動く絵の上限を書きません"
        );
        return None;
    };
    let key = persist_key(kind).to_canonical_key();
    let limits = AnimationLimits::report();
    let before = match kind {
        LimitKind::Frames => limits.frames.value,
        LimitKind::Pixels => limits.pixels.value,
        LimitKind::TotalPixels => limits.total_pixels.value,
    };
    Some(Box::new(move || {
        let answer = Answer::new(
            done,
            SettingsWritten {
                seat,
                item,
                serial,
                before: Some(SettingValue::Integer(IntegerEntry::Value(before))),
                value: SettingValue::Integer(IntegerEntry::Value(value)),
                outcome: None,
            },
        );
        let outcome = kvs.put(PersistScope::App, &[(&key, &value.to_string())]);
        if outcome == WriteOutcome::Written {
            AnimationLimits::set_remembered(kind, Some(value));
        }
        answer.send(outcome);
    }))
}

#[cfg(test)]
#[path = "limits_memory_tests.rs"]
mod tests;
