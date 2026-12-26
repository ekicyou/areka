//! ログを残す日数の、窓に出す値と、App の範囲の書き手の席の記憶への書き。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, IntegerEntry, MAX_INTEGER_ENTRY, SettingValue};
use areka_session::ghost_session::ghost_seats::app_scope_writer_seat;
use areka_session::log_file::retention::{DEFAULT_KEEP_DAYS, MAX_KEEP_DAYS, read_keep_days};
use areka_sylphya::persist::PersistScope;
use areka_sylphya::{Kvs, PersistKey, WriteOutcome};
use bevy_ecs::world::World;

use super::model::KEEP_DAYS;
use super::{Answer, SeatKvs, SettingsChangeSender, SettingsWritten, seat_kvs};
use crate::write_queue::Job;

const _: () = assert!(MAX_KEEP_DAYS == MAX_INTEGER_ENTRY);

static SHOWN: AtomicU64 = AtomicU64::new(DEFAULT_KEEP_DAYS);

/// 起動のときに記憶から読み、窓に出す値にする（読めなければ 7）。
pub(crate) fn load_at_boot(app_profile_dir: &Path) {
    let days = read_keep_days(app_profile_dir).unwrap_or(DEFAULT_KEEP_DAYS);
    SHOWN.store(days, Ordering::Relaxed);
}

/// 窓に出す値（もう一方の areka が変えた日数は、次の起動で出る）。
pub(crate) fn shown() -> u64 {
    SHOWN.load(Ordering::Relaxed)
}

/// App の範囲の書き手の席の記憶。
pub(crate) fn writer_kvs(world: &World) -> Option<SeatKvs> {
    app_scope_writer_seat(world).and_then(|writer| seat_kvs(world, writer))
}

/// 残す日数を覚え、書けたら窓に出す値も替える。
pub(crate) fn write(kvs: &Kvs, days: u64) -> WriteOutcome {
    let key = PersistKey::LogKeepDays.to_canonical_key();
    let outcome = kvs.put(PersistScope::App, &[(&key, &days.to_string())]);
    if outcome == WriteOutcome::Written {
        SHOWN.store(days, Ordering::Relaxed);
    }
    outcome
}

/// 残す日数を書く仕事を作る。
///
/// 書き手の席が無ければ warn を残して `None`（呼び手は書かずにその番号を受けたことにする）。
pub(crate) fn write_job(
    world: &World,
    seat: GhostSeatId,
    days: u64,
    serial: Option<EditSerial>,
    done: SettingsChangeSender,
) -> Option<Job> {
    let Some(kvs) = writer_kvs(world) else {
        tracing::warn!(
            event = "setting_write_unavailable",
            item = KEEP_DAYS.0,
            value = days,
            "[settings] App の範囲の記憶の書き手の席が無いので、記録を残す日数を書きません"
        );
        return None;
    };
    let before = shown();
    Some(Box::new(move || {
        let answer = Answer::new(
            done,
            SettingsWritten {
                seat,
                item: KEEP_DAYS,
                serial,
                before: Some(SettingValue::Integer(IntegerEntry::Value(before))),
                value: SettingValue::Integer(IntegerEntry::Value(days)),
                outcome: None,
            },
        );
        answer.send(write(&kvs, days));
    }))
}

/// 窓の外（MCP）で書けた残す日数を窓口へ返す知らせ（番号と前の値なし）。
pub(crate) fn written_outside(seat: GhostSeatId, days: u64) -> SettingsWritten {
    SettingsWritten {
        seat,
        item: KEEP_DAYS,
        serial: None,
        before: None,
        value: SettingValue::Integer(IntegerEntry::Value(days)),
        outcome: Some(WriteOutcome::Written),
    }
}

#[cfg(test)]
#[path = "log_keep_tests.rs"]
pub(crate) mod tests;
