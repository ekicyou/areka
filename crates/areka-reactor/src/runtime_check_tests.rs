use std::cell::Cell;

use super::*;
use crate::api::REQUIRED_RUNTIME;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parse_full_name_reads_version_and_arch() {
    assert_eq!(
        parse_full_name("Microsoft.WindowsAppRuntime.2_2.7.2.0_x64__8wekyb3d8bbwe"),
        Some((RuntimeVersion([2, 7, 2, 0]), Arch::X64))
    );
    assert_eq!(
        parse_full_name("Microsoft.WindowsAppRuntime.2_2.6.4.0_arm64__8wekyb3d8bbwe"),
        Some((RuntimeVersion([2, 6, 4, 0]), Arch::Arm64))
    );
    assert_eq!(
        parse_full_name("Microsoft.WindowsAppRuntime.2_2.6.4.0_x86__8wekyb3d8bbwe"),
        Some((RuntimeVersion([2, 6, 4, 0]), Arch::X86))
    );
    assert_eq!(
        parse_full_name("Microsoft.WindowsAppRuntime.2_2.6.4.0_neutral__8wekyb3d8bbwe"),
        Some((RuntimeVersion([2, 6, 4, 0]), Arch::Neutral))
    );
}

#[test]
fn parse_full_name_rejects_malformed_names() {
    for bad in [
        "",
        "Microsoft.WindowsAppRuntime.2",
        "Microsoft.WindowsAppRuntime.2_2.7.2_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.7.2.0.1_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.7.x.0_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.70000.2.0_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.7.2.0_mips__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.7.2.0_x64_8wekyb3d8bbwe",
    ] {
        assert_eq!(parse_full_name(bad), None, "{bad}");
    }
}

#[test]
fn classify_empty_family_is_missing() {
    assert_eq!(
        classify(&[], Arch::X64, REQUIRED_RUNTIME),
        RuntimeReport::Missing
    );
}

#[test]
fn classify_other_arch_only_is_missing() {
    let list = names(&[
        "Microsoft.WindowsAppRuntime.2_2.7.2.0_x86__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.7.2.0_arm64__8wekyb3d8bbwe",
        "broken",
    ]);
    assert_eq!(
        classify(&list, Arch::X64, REQUIRED_RUNTIME),
        RuntimeReport::Missing
    );
}

#[test]
fn classify_old_versions_only_is_too_old_with_the_highest() {
    let list = names(&[
        "Microsoft.WindowsAppRuntime.2_2.5.0.0_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.6.3.9_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.6.1.0_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsAppRuntime.2_2.9.0.0_arm64__8wekyb3d8bbwe",
    ]);
    assert_eq!(
        classify(&list, Arch::X64, REQUIRED_RUNTIME),
        RuntimeReport::TooOld {
            found: RuntimeVersion([2, 6, 3, 9])
        }
    );
}

#[test]
fn classify_neutral_counts_as_the_same_arch() {
    let list = names(&["Microsoft.WindowsAppRuntime.2_2.5.0.0_neutral__8wekyb3d8bbwe"]);
    assert_eq!(
        classify(&list, Arch::Arm64, REQUIRED_RUNTIME),
        RuntimeReport::TooOld {
            found: RuntimeVersion([2, 5, 0, 0])
        }
    );
}

#[test]
fn classify_required_or_newer_present_is_check_failure() {
    for found in ["2.6.4.0", "2.8.1.0"] {
        let list = names(&[&format!(
            "Microsoft.WindowsAppRuntime.2_{found}_x64__8wekyb3d8bbwe"
        )]);
        assert!(
            matches!(
                classify(&list, Arch::X64, REQUIRED_RUNTIME),
                RuntimeReport::CheckFailed { .. }
            ),
            "{found}"
        );
    }
}

#[test]
fn pretend_absent_answers_missing_without_os_call() {
    let called = Cell::new(false);
    let report = check_with(RuntimeCheck::PretendAbsent, || {
        called.set(true);
        RuntimeReport::Present {
            found: REQUIRED_RUNTIME,
        }
    });
    assert_eq!(report, RuntimeReport::Missing);
    assert!(!called.get());
}

#[test]
fn os_mode_uses_the_os_answer() {
    let report = check_with(RuntimeCheck::Os, || RuntimeReport::TooOld {
        found: RuntimeVersion([2, 5, 0, 0]),
    });
    assert_eq!(
        report,
        RuntimeReport::TooOld {
            found: RuntimeVersion([2, 5, 0, 0])
        }
    );
}

#[test]
fn packed_required_version_matches_package_version_layout() {
    assert_eq!(pack_version(REQUIRED_RUNTIME), 0x0002_0006_0004_0000);
}

#[test]
fn process_arch_matches_the_build_target() {
    let expected = match std::env::consts::ARCH {
        "x86_64" => Some(Arch::X64),
        "x86" => Some(Arch::X86),
        "aarch64" => Some(Arch::Arm64),
        _ => None,
    };
    assert_eq!(process_arch(), expected);
}

#[test]
fn source_has_no_message_box_call() {
    let src = include_str!("runtime_check.rs");
    for word in ["MessageBox", "TaskDialog", "ShellExecute"] {
        assert!(!src.contains(word), "{word}");
    }
}

#[test]
fn skip_packaged_answers_skipped_without_os_call() {
    let called = Cell::new(false);
    let report = check_with(RuntimeCheck::SkipPackaged, || {
        called.set(true);
        RuntimeReport::Missing
    });
    assert_eq!(report, RuntimeReport::Skipped);
    assert!(!called.get());
}
