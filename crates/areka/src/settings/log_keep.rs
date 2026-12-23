//! ログを残す日数の、窓に出す値と、App の範囲の書き手の席の記憶への書き。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_reactor::MAX_INTEGER_ENTRY;
use areka_session::ghost_session::ghost_seats::app_scope_writer_seat;
use areka_session::log_file::retention::{DEFAULT_KEEP_DAYS, MAX_KEEP_DAYS, read_keep_days};
use areka_sylphya::persist::PersistScope;
use areka_sylphya::{Kvs, PersistKey, WriteOutcome};
use bevy_ecs::world::World;

use super::seat_kvs;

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
pub(crate) fn writer_kvs(world: &World) -> Option<Kvs> {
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

#[cfg(test)]
#[path = "log_keep_tests.rs"]
pub(super) mod tests;
