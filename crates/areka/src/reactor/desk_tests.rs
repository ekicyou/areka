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
fn config_takes_the_tray_group_for_the_standard_icon_and_reads_other_pictures_for_both_places() {
    // SAFETY: テストスレッドの COM 初期化。結果は既初期化でも続けてよいので捨てる。
    unsafe {
        let _ = crate::bindings::CoInitializeEx(
            std::ptr::null_mut(),
            crate::bindings::COINIT_MULTITHREADED as u32,
        );
    }
    let tmp = temp_path_kit::TempPath::under_target("reactor-desk-picture");
    let path = tmp.child("icon.png");
    image::save_buffer(
        &path,
        &[0, 0, 255, 255],
        1,
        1,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
    let config = config(RuntimeCheck::PretendAbsent);
    assert_eq!(config.tray.standard_icon, 2);
    for decode in [config.tray.decode, config.menu_pictures.decode] {
        let got = decode(&path).unwrap();
        assert_eq!(
            (got.width, got.height, got.bgra),
            (1, 1, vec![255, 0, 0, 255])
        );
    }
}

#[test]
fn config_finds_list_pictures_only_inside_the_ghost_folder() {
    let tmp = temp_path_kit::TempPath::under_target("reactor-desk-menu-picture");
    let ghost = tmp.child("ghost");
    std::fs::create_dir_all(&ghost).unwrap();
    let inside = ghost.join("icon.png");
    let outside = tmp.child("outside.png");
    for path in [&inside, &outside] {
        std::fs::write(path, b"x").unwrap();
    }
    let resolve = config(RuntimeCheck::PretendAbsent).menu_pictures.resolve;
    assert_eq!(resolve(&ghost, "icon.png"), Ok(inside));
    assert_eq!(
        resolve(&ghost, outside.to_str().unwrap()),
        Err(areka_reactor::UnusablePicture {
            file: outside,
            reason: "outside_ghost".to_owned(),
        })
    );
}
