use super::*;

use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_session::ghost_seats::app_scope_writer_seat;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistOutcome, ScopeRoots, save_scope};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::world::waking_channel;

use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use crate::write_queue::push;

fn plant(app_dir: &Path, entries: Vec<(PersistKey, String)>) {
    let roots = ScopeRoots {
        app: Some(app_dir.to_path_buf()),
        ..ScopeRoots::default()
    };
    assert_eq!(
        save_scope(PersistScope::App, &roots, &fs_backend(), entries),
        PersistOutcome::Saved
    );
}

fn unreadable(events: &[log_capture_kit::CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "animation_limit_memory_unreadable")
        .into_iter()
        .map(|e| {
            (
                e.field_str("key").unwrap_or_default().to_owned(),
                e.field_str("value").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[test]
fn nothing_remembered_reads_as_none_without_a_record() {
    let tmp = TempPath::new("limits-memory-none");
    let (read, events) = capture(|| read_remembered(&tmp.child("app-profile")));
    assert_eq!(
        (read, unreadable(&events)),
        ([None, None, None], Vec::new())
    );
}

#[test]
fn only_integers_of_one_or_more_are_remembered_and_the_rest_leave_a_warn() {
    let tmp = TempPath::new("limits-memory-values");
    let app_dir = tmp.child("app-profile");
    plant(
        &app_dir,
        vec![
            (PersistKey::AnimatedImageMaxFrames, "0".to_owned()),
            (PersistKey::AnimatedImageMaxPixels, "abc".to_owned()),
            (PersistKey::AnimatedImageMaxTotalPixels, "1024".to_owned()),
        ],
    );
    let (read, events) = capture(|| read_remembered(&app_dir));
    let warns = events_named(&events, "animation_limit_memory_unreadable")
        .iter()
        .all(|e| e.level == tracing::Level::WARN);
    assert_eq!(
        (read, unreadable(&events), warns),
        (
            [None, None, Some(1024)],
            vec![
                ("areka.animated_image.max_frames".to_owned(), "0".to_owned()),
                (
                    "areka.animated_image.max_pixels".to_owned(),
                    "abc".to_owned()
                ),
            ],
            true
        )
    );
}

#[test]
fn a_remembered_limit_of_more_than_ten_digits_is_unreadable() {
    let tmp = TempPath::new("limits-memory-ten-digits");
    let app_dir = tmp.child("app-profile");
    plant(
        &app_dir,
        vec![
            (PersistKey::AnimatedImageMaxFrames, "9999999999".to_owned()),
            (PersistKey::AnimatedImageMaxPixels, "10000000000".to_owned()),
        ],
    );
    let (read, events) = capture(|| read_remembered(&app_dir));
    assert_eq!(
        (read, unreadable(&events)),
        (
            [Some(9_999_999_999), None, None],
            vec![(
                "areka.animated_image.max_pixels".to_owned(),
                "10000000000".to_owned()
            )]
        )
    );
}

#[test]
fn without_a_writer_seat_nothing_is_queued_and_a_warn_is_left() {
    let world = World::new();
    let (done, written) = waking_channel();
    let (job, events) = capture(|| {
        write_job(
            &world,
            GhostSeatId::FIRST,
            LimitKind::Frames,
            9,
            Some(EditSerial(3)),
            done,
        )
    });
    assert_eq!(
        (
            job.is_none(),
            events_named(&events, "setting_write_unavailable").len(),
            written.try_recv().is_err()
        ),
        (true, 1, true)
    );
}

#[test]
fn a_written_limit_is_what_the_current_limits_return() {
    let _turn = log_keep::tests::take_turn();
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let seat = app_scope_writer_seat(&rig.world).expect("書き手の席がある");
    // 既定より 1 大きいだけなので、並んで走るテストの読み込みを妨げない。
    let value = AnimationLimits::default().max_frames + 1;

    let before = AnimationLimits::report().frames.value;
    let (done, written) = waking_channel();
    let job = write_job(
        &rig.world,
        seat,
        LimitKind::Frames,
        value,
        Some(EditSerial(7)),
        done,
    )
    .expect("書きの仕事を作れる");
    push(&mut rig.world, job).expect("積める");
    let got = written.recv_timeout(SPIN_WAIT).expect("書けたが届く");
    let current = AnimationLimits::current().max_frames;
    AnimationLimits::set_remembered(LimitKind::Frames, None);
    let down = rig.shutdown();

    assert_eq!(
        (got, down),
        (
            SettingsWritten {
                seat,
                item: MAX_FRAMES,
                serial: Some(EditSerial(7)),
                before: Some(SettingValue::Integer(IntegerEntry::Value(before))),
                value: SettingValue::Integer(IntegerEntry::Value(value)),
                outcome: Some(WriteOutcome::Written),
            },
            true
        )
    );
    if std::env::var_os("AREKA_ANIMATED_IMAGE_MAX_FRAMES").is_none() {
        assert_eq!(current, value);
    }
}
