//! `reactor::desk` の決定論テスト。本番の `Foundation::start` は呼ばない。

use super::*;
use log_capture_kit::capture;
use tracing::Level;

#[test]
fn stop_without_the_desk_does_nothing() {
    let mut world = World::new();
    let budget = WaitBudget {
        started: Instant::now(),
        limit: STOP_LIMIT,
    };
    let ((), events) = capture(|| stop(&mut world, budget));
    assert!(events.is_empty(), "{events:?}");
    assert!(world.get_non_send::<ReactorDesk>().is_none());
}

#[test]
fn each_stop_answer_is_recorded_at_its_weight() {
    let waited = Duration::from_millis(12);
    for (report, level, event) in [
        (StopReport::Stopped { waited }, Level::INFO, "reactor_stop"),
        (
            StopReport::TimedOut {
                waited,
                limit: STOP_LIMIT,
            },
            Level::ERROR,
            "reactor_stop_timeout",
        ),
        (StopReport::NothingToStop, Level::DEBUG, "reactor_stop"),
    ] {
        let ((), events) = capture(|| record_stop(report));
        assert_eq!(events.len(), 1, "{report:?}: {events:?}");
        assert_eq!(events[0].level, level, "{report:?}");
        assert_eq!(events[0].field_str("event"), Some(event), "{report:?}");
    }
}

#[test]
fn timed_out_stop_records_the_limit() {
    let ((), events) = capture(|| {
        record_stop(StopReport::TimedOut {
            waited: Duration::ZERO,
            limit: Duration::ZERO,
        })
    });
    assert_eq!(events[0].field("limit_ms"), Some("0"));
    assert_eq!(events[0].field("waited_ms"), Some("0"));
}

#[test]
fn config_writes_the_tray_icon_under_the_areka_temp_folder() {
    let config = config(RuntimeCheck::PretendAbsent);
    assert_eq!(config.runtime_check, RuntimeCheck::PretendAbsent);
    assert_eq!(config.start_limit, START_LIMIT);
    assert_eq!(config.notify_icon.tooltip, "areka");
    assert_eq!(&config.notify_icon.ico_bytes[..4], &[0, 0, 1, 0]);
    let path = &config.notify_icon.ico_path;
    assert!(path.is_absolute(), "{}", path.display());
    assert!(
        path.ends_with(
            std::path::Path::new("areka").join(format!("notify-icon-{}.ico", std::process::id()))
        ),
        "{}",
        path.display()
    );
}

#[test]
fn no_stop_answer_changes_the_exit_code() {
    let waited = Duration::from_millis(12);
    for report in [
        StopReport::Stopped { waited },
        StopReport::TimedOut {
            waited,
            limit: STOP_LIMIT,
        },
        StopReport::NothingToStop,
    ] {
        let (out, _) = capture(|| {
            crate::finish_after_run(Ok(()), false, || {
                record_stop(report);
                Ok(())
            })
        });
        assert!(out.is_ok(), "{report:?}");
    }
}

#[test]
fn config_takes_the_tray_group_for_the_standard_icon_and_refuses_other_pictures() {
    let config = config(RuntimeCheck::PretendAbsent);
    assert_eq!(config.tray.standard_icon, 2);
    assert!((config.tray.decode)(std::path::Path::new("icon.png")).is_err());
}
