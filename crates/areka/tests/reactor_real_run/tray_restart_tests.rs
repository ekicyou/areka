//! 立ち上げ直しと拡大率の変化の走りの、記録の読みの決定論テスト。

use real_run_kit::RealRun;

use super::*;

const SHOWN_A: &str = r#"INFO event="tray_icon_shown" seat=0 ghost="emo2" uid=2 picture="standard" size=32 why="new" attempts=1"#;
const UPDATED_A: &str = r#"INFO event="tray_icon_updated" seat=0 ghost="emo2" uid=2 picture="standard" size=24 why="shell_restarted" attempts=1"#;
const SHOWN_B: &str = r#"INFO event="tray_icon_shown" seat=1 ghost="Emily/Phase4.5" uid=3 picture="ghost" size=24 why="retry" attempts=2"#;

#[test]
fn the_last_size_of_each_icon_and_whether_the_reapply_came_are_read() {
    let (whys, skipped, sizes) = reapplied(&[SHOWN_A, UPDATED_A, SHOWN_B, UPDATED_A], &[2, 3]);
    assert_eq!(whys, ["shell_restarted"]);
    assert!(skipped.is_empty());
    assert_eq!(sizes, vec![Some(24), Some(24)]);
}

#[test]
fn a_display_message_reapply_is_read_by_its_why() {
    let line = UPDATED_A.replace("shell_restarted", "dpi_changed");
    let (whys, _, sizes) = reapplied(&[SHOWN_A, &line], &[2]);
    assert_eq!(whys, ["dpi_changed"]);
    assert_eq!(sizes, vec![Some(24)]);
}

#[test]
fn without_a_reapply_line_no_why_is_read() {
    let (whys, _, sizes) = reapplied(&[SHOWN_A, SHOWN_B], &[2, 3, 4]);
    assert!(whys.is_empty());
    assert_eq!(sizes, vec![Some(32), Some(24), None]);
}

const SKIPPED_LINE: &str =
    r#"DEBUG event="tray_rescale_skipped" why="setting_change" size=32 current=32"#;

#[test]
fn skipped_rescales_are_read_apart_from_reapplies() {
    let line = UPDATED_A.replace("shell_restarted", "display_change");
    let (whys, skipped, _) = reapplied(&[SKIPPED_LINE, &line, SKIPPED_LINE], &[2]);
    assert_eq!(whys, ["display_change"]);
    assert_eq!(skipped, ["setting_change"]);
}

#[test]
fn the_sizes_before_end_at_the_first_reapply_after_the_mark() {
    let lines = [SHOWN_A, SHOWN_B, SKIPPED_LINE, UPDATED_A, SHOWN_B];
    assert_eq!(first_reapply(&lines, 0), 3);
    assert_eq!(first_reapply(&lines, 4), 5);
    assert_eq!(
        reapplied(&lines[..first_reapply(&lines, 0)], &[2, 3]).2,
        vec![Some(32), Some(24)]
    );
}

const CHANGED: &str = r#"INFO event="tray_icon_updated" seat=1 ghost="emo2" uid=2 picture="ghost" size=32 why="changed" attempts=1"#;
const RETURNED: &str = r#"INFO event="tray_icon_shown" seat=1 ghost="emo2" uid=2 picture="ghost" size=24 why="shell_restarted" attempts=1"#;

#[test]
fn the_only_reapply_line_after_the_mark_is_read_whatever_the_child_wrote_to_stderr() {
    // A child that ends at once; its two log files are then written by hand.
    let mut run = RealRun::new(std::env::current_exe().unwrap())
        .without_shiori_host()
        .arg("--list")
        .spawn();
    run.wait_exit();
    let t = Icons {
        run,
        rec: Records::new(OUT_DIR, "mark-test"),
        receiver: 0,
        other: 0,
        other_rect: [0; 4],
        not_met: Vec::new(),
    };
    for stderr in ["", "first\nsecond\n"] {
        let before = format!("INFO started\n{CHANGED}\n");
        std::fs::write(t.run.stderr_path(), stderr).unwrap();
        std::fs::write(t.run.stdout_path(), &before).unwrap();
        let mark = t.line_count();
        assert!(t.log_after(mark).is_empty());
        std::fs::write(t.run.stdout_path(), format!("{before}{RETURNED}\n")).unwrap();

        assert_eq!(t.log_after(mark), [RETURNED], "{stderr:?}");
        let (whys, _, sizes) = t.reapplied_since(mark, &[2]);
        assert_eq!(whys, ["shell_restarted"], "{stderr:?}");
        assert_eq!(sizes, [Some(24)], "{stderr:?}");
        assert_eq!(t.sizes_before(mark, &[2]), [Some(32)], "{stderr:?}");
    }
}
