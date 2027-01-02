//! 起動の依頼を動いている areka へ引き渡すときの持ち物と、記録を残さない `callghost` の判断のテスト。

use std::path::PathBuf;

use log_capture_kit::{capture, events_named};
use temp_path_kit::TempPath;

use super::*;
use crate::install::ends::tests as ends;

/// exe の隣に `initial_install.nar` を置き、相対と絶対の書庫を書いた順に渡した持ち物。
fn startup(exe: &TempPath) -> (StartupInstall, PathBuf) {
    let initial = exe.child(INITIAL_INSTALL_FILE);
    std::fs::write(&initial, b"nar").expect("書庫の代わり");
    let args = InstallArgs {
        archives: vec![PathBuf::from("rel.nar"), exe.child("abs.nar")],
        call_ghost: true,
        delete_source: false,
    };
    let startup = StartupInstall::new_with(args, Some(exe.path().to_path_buf()));
    (startup, initial)
}

#[test]
fn request_shows_absolute_archives_in_written_order_with_both_words() {
    let exe = TempPath::under_target("startup-handover-request");
    let (mut startup, _) = startup(&exe);
    let request = startup.request();
    let cwd = std::env::current_dir().expect("今のフォルダ");
    assert_eq!(
        request.archives,
        [cwd.join("rel.nar"), exe.child("abs.nar")],
        "initial_install.nar は入れない"
    );
    assert!(request.call_ghost && !request.delete_source);

    startup.handed_over();
    let request = startup.request();
    assert!(request.archives.is_empty() && !request.call_ghost && !request.delete_source);

    let words = |call_ghost, delete_source| {
        let args = InstallArgs {
            archives: Vec::new(),
            call_ghost,
            delete_source,
        };
        let startup = StartupInstall::new_with(args, None);
        let request = startup.request();
        (request.call_ghost, request.delete_source)
    };
    assert_eq!(words(false, true), (false, true));
}

#[test]
fn dropping_after_handover_warns_nothing_and_leaves_initial_install() {
    let exe = TempPath::under_target("startup-handover-done");
    let (mut startup, initial) = startup(&exe);
    let ((), events) = capture(|| {
        startup.handed_over();
        drop(startup);
    });
    assert!(events.is_empty(), "{events:?}");
    assert!(initial.is_file(), "initial_install.nar には触らない");
}

#[test]
fn dropping_without_handover_warns_once_even_after_request() {
    let exe = TempPath::under_target("startup-handover-failed");
    let (startup, _) = startup(&exe);
    let ((), events) = capture(|| {
        startup.request();
        drop(startup);
    });
    let warned = events_named(&events, "startup_install_not_submitted");
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert_eq!(warned[0].field_str("reason"), Some("boot_stopped"));
}

#[test]
fn judge_answers_from_the_facts_alone_and_records_nothing() {
    let ghost = |folder: &str| ArchiveEnd::Installed(vec![ends::item("ghost", folder)]);
    let two = [ghost("first"), ghost("last"), ArchiveEnd::Refused];
    let positional = Some(BootTarget::Positional);
    let choose = CallGhost::Choose {
        folder: "last".to_owned(),
    };
    for (requested, readonly, boot_target, ends, expected) in [
        (false, true, positional, &two[..], CallGhost::NotRequested),
        (
            true,
            true,
            positional,
            &two[..],
            CallGhost::Skip(CallGhostSkip::Readonly),
        ),
        (
            true,
            false,
            positional,
            &two[..],
            CallGhost::Skip(CallGhostSkip::BootTargetGiven(BootTarget::Positional)),
        ),
        (
            true,
            false,
            None,
            &two[2..],
            CallGhost::Skip(CallGhostSkip::NoGhostInstalled),
        ),
        (true, false, None, &two[..], choose),
    ] {
        let facts = CallGhostFacts {
            requested,
            readonly,
            boot_target,
            ends,
        };
        let (answer, events) = capture(|| judge_call_ghost(&facts));
        assert_eq!(answer, expected);
        assert!(events.is_empty(), "{events:?}");
    }
}
