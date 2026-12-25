use super::*;

use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};

use areka_reactor::{FoundationState, SettingControl, SettingsNotice, SettingsWindowDescription};
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistOutcome, ScopeRoots, WriteFailed, save_scope};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use crate::settings::tests::{fake_world, refreshed, seat};
use crate::settings::{SettingsDesk, change_sender, drain_written, on_notice};
use crate::write_queue::{WriteQueue, push};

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

// ---- 設定の窓の項目 ----

/// 送り直した記述ごとの、日数の欄の値・変えられるか・受けた番号。
fn days_fields(sent: &[SettingsWindowDescription]) -> Vec<(u64, bool, EditSerial)> {
    sent.iter()
        .flat_map(|description| &description.pages)
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .filter(|item| item.id == KEEP_DAYS)
        .map(|item| match item.control {
            SettingControl::Integer { value, .. } => (value, item.enabled, item.acked),
            ref other => panic!("整数の欄のはず: {other:?}"),
        })
        .collect()
}

/// 設定の窓を `shown` の席で開いている形にし、送り直した日数の欄を読む関数を返す。
pub(crate) fn watch_days_field(
    world: &mut World,
    shown: GhostSeatId,
) -> impl Fn() -> Vec<(u64, bool, EditSerial)> + use<> {
    let (_, fake) = fake_world(FoundationState::Usable);
    world.insert_non_send(std::rc::Rc::clone(&fake));
    world.insert_non_send(open_desk(shown));
    move || days_fields(&refreshed(&fake))
}

fn open_desk(shown: GhostSeatId) -> SettingsDesk {
    SettingsDesk {
        open: true,
        shown: Some(shown),
        ..SettingsDesk::default()
    }
}

fn entered(entry: IntegerEntry, serial: u64) -> SettingsNotice {
    SettingsNotice::Changed {
        item: KEEP_DAYS,
        value: SettingValue::Integer(entry),
        serial: EditSerial(serial),
    }
}

#[test]
fn days_entered_in_the_window_are_remembered_and_sent_back() {
    let _turn = take_turn();
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let app_dir = rig.app_dir();
    let shown_seat = app_scope_writer_seat(&rig.world).expect("書き手の席がある");
    let (_, fake) = fake_world(FoundationState::Usable);
    rig.world.insert_non_send(std::rc::Rc::clone(&fake));
    rig.world.insert_non_send(open_desk(shown_seat));

    let mut rounds = Vec::new();
    for (days, serial) in [(1, 1), (9_999_999_999, 2)] {
        on_notice(&mut rig.world, entered(IntegerEntry::Value(days), serial));
        let (tx, rx) = mpsc::channel();
        push(
            &mut rig.world,
            Box::new(move || {
                let _ = tx.send(());
            }),
        )
        .expect("積める");
        rx.recv_timeout(SPIN_WAIT).expect("書きの列が進む");
        let ((), events) = capture(|| drain_written(&mut rig.world));
        let changed: Vec<_> = events_named(&events, "setting_changed")
            .into_iter()
            .map(|e| {
                (
                    e.field("before").map(str::to_owned),
                    e.field("after").map(str::to_owned),
                )
            })
            .collect();
        rounds.push((read_keep_days(&app_dir), changed));
    }
    let sent = days_fields(&refreshed(&fake));
    let down = rig.shutdown();

    let text = |days: u64| Some(format!("Integer(Value({days}))"));
    assert_eq!(
        (rounds, sent, down),
        (
            vec![
                (Some(1), vec![(text(7), text(1))]),
                (Some(9_999_999_999), vec![(text(1), text(9_999_999_999))]),
            ],
            vec![
                (1, true, EditSerial(1)),
                (9_999_999_999, true, EditSerial(2)),
            ],
            true
        )
    );
}

#[test]
fn values_that_are_not_days_are_not_queued_and_the_field_goes_back() {
    let _turn = take_turn();
    SHOWN.store(30, Ordering::Relaxed);
    for entry in [
        IntegerEntry::Value(0),
        IntegerEntry::Value(10_000_000_000),
        IntegerEntry::NotInteger,
    ] {
        let (mut world, fake) = fake_world(FoundationState::Usable);
        let a = seat(&mut world, "a", 100, true);
        world.insert_non_send(open_desk(a));

        let ((), events) = capture(|| on_notice(&mut world, entered(entry, 5)));

        assert_eq!(
            (
                events_named(&events, "setting_rejected").len(),
                days_fields(&refreshed(&fake)),
                world.get_non_send::<WriteQueue>().is_none(),
                shown(),
            ),
            (1, vec![(30, true, EditSerial(5))], true, 30),
            "{entry:?}"
        );
    }
}

#[test]
fn without_a_writer_seat_the_window_leaves_a_warn_and_goes_back() {
    let _turn = take_turn();
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    world.insert_non_send(open_desk(a));

    let ((), events) = capture(|| on_notice(&mut world, entered(IntegerEntry::Value(9), 6)));

    let warned: Vec<_> = events_named(&events, "setting_write_unavailable")
        .into_iter()
        .map(|e| (e.level, e.field("item").map(str::to_owned)))
        .collect();
    assert_eq!(
        (
            warned,
            days_fields(&refreshed(&fake)),
            world.get_non_send::<WriteQueue>().is_none(),
        ),
        (
            vec![(tracing::Level::WARN, Some(KEEP_DAYS.0.to_string()))],
            vec![(7, true, EditSerial(6))],
            true
        )
    );
}

#[test]
fn days_written_outside_the_window_reach_the_open_field_without_a_record() {
    let _turn = take_turn();
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    world.insert_non_send(open_desk(a));
    SHOWN.store(14, Ordering::Relaxed);
    change_sender(&world)
        .expect("窓口がある")
        .send(written_outside(a, 14))
        .expect("送れる");

    let ((), events) = capture(|| drain_written(&mut world));

    assert_eq!(
        (events.len(), days_fields(&refreshed(&fake))),
        (0, vec![(14, true, EditSerial(0))])
    );
}

#[test]
fn a_readonly_run_shows_the_days_but_does_not_let_them_change() {
    let _turn = take_turn();
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    world.insert_resource(areka_session::readonly::ReadOnlyRun);
    world.insert_non_send(open_desk(a));

    crate::settings::on_opened(&mut world);

    assert_eq!(days_fields(&refreshed(&fake)), [(7, false, EditSerial(0))]);
}
