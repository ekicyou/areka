use super::*;

use std::sync::{Mutex, MutexGuard, PoisonError};

use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistOutcome, ScopeRoots, WriteFailed, save_scope};
use temp_path_kit::TempPath;

use crate::sample_test_support::switch_rig;

static SERIAL: Mutex<()> = Mutex::new(());

/// 窓に出す値と動く絵の上限（どちらもプロセスに 1 つ）に触る番。放すときに日数を 7 へ戻す。
pub(crate) struct Turn {
    _held: MutexGuard<'static, ()>,
}

pub(crate) fn take_turn() -> Turn {
    Turn {
        _held: SERIAL.lock().unwrap_or_else(PoisonError::into_inner),
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        SHOWN.store(7, Ordering::Relaxed);
    }
}

fn remember(app_dir: &Path, days: &str) {
    let roots = ScopeRoots {
        app: Some(app_dir.to_path_buf()),
        ..ScopeRoots::default()
    };
    assert_eq!(
        save_scope(
            PersistScope::App,
            &roots,
            &fs_backend(),
            vec![(PersistKey::LogKeepDays, days.to_owned())],
        ),
        PersistOutcome::Saved
    );
}

#[test]
fn boot_shows_the_remembered_days_and_seven_for_anything_else() {
    let _turn = take_turn();
    let tmp = TempPath::under_target("log-keep-boot");
    for (text, days) in [
        (None, 7),
        (Some("1"), 1),
        (Some("9999999999"), 9_999_999_999),
        (Some("0"), 7),
        (Some("たくさん"), 7),
    ] {
        if let Some(text) = text {
            remember(tmp.path(), text);
        }
        SHOWN.store(30, Ordering::Relaxed);
        load_at_boot(tmp.path());
        assert_eq!(shown(), days, "{text:?}");
    }

    std::fs::write(
        tmp.child("sylphya.sqlite"),
        "SQLite でない中身。".repeat(100),
    )
    .unwrap();
    SHOWN.store(30, Ordering::Relaxed);
    load_at_boot(tmp.path());
    assert_eq!(shown(), 7, "読めない記憶");
}

#[test]
fn the_settings_boot_load_also_reads_the_days() {
    let _turn = take_turn();
    let tmp = TempPath::under_target("log-keep-boot-wiring");
    remember(tmp.path(), "12");
    crate::settings::load_at_boot(tmp.path());
    assert_eq!(shown(), 12);
}

#[test]
fn only_a_written_value_is_shown_and_it_reads_back_from_the_memory() {
    let _turn = take_turn();
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let app_dir = rig.app_dir();
    let kvs = writer_kvs(&rig.world).expect("書き手の席の記憶がある");

    let written = (write(&kvs, 30), shown(), read_keep_days(&app_dir));
    let down = rig.shutdown();
    let stopped = (write(&kvs, 5), shown(), read_keep_days(&app_dir));

    assert_eq!(
        (written, down, stopped),
        (
            (WriteOutcome::Written, 30, Some(30)),
            true,
            (WriteOutcome::Failed(WriteFailed::Stopped), 30, Some(30)),
        )
    );
}

#[test]
fn without_a_writer_seat_there_is_no_memory_to_write() {
    assert!(writer_kvs(&World::new()).is_none());
}
