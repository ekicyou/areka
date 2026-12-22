//! 並び・見つからない根・隠れの記録の決定論テスト。
//!
//! 値だけを組んで渡し、ログの捕捉（`log-capture-kit`）で行を数える。fs は見ない。

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::roots::{EXE_TOKEN, RootStatus};
use areka_ghost::{BasewareRoot, BasewareRoots, Hidden, StoreKind};
use log_capture_kit::capture;
use std::path::PathBuf;

fn hidden(folder: &str) -> Hidden {
    Hidden {
        kind: StoreKind::Ghost,
        folder: folder.to_owned(),
        hidden: PathBuf::from(format!(r"C:\b\ghost\{folder}")),
        by: PathBuf::from(format!(r"C:\a\ghost\{folder}")),
    }
}

fn resolved(found: &[(&str, bool)], skipped: Vec<RootSkip>, fell_back: bool) -> ResolvedRoots {
    ResolvedRoots {
        roots: BasewareRoots::new(
            found
                .iter()
                .map(|(d, _)| BasewareRoot::new(PathBuf::from(d)))
                .collect(),
        ),
        origin: RootsOrigin::Memory,
        status: found
            .iter()
            .map(|(d, f)| RootStatus {
                dir: PathBuf::from(d),
                found: *f,
            })
            .collect(),
        skipped,
        memory_fell_back: fell_back,
    }
}

#[test]
fn hidden_items_one_line_each_plus_count() {
    let ((), events) = capture(|| log_hidden(&[hidden("a"), hidden("b")], ReportOccasion::Change));
    let items = events_named(&events, "root_hidden_item");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|e| e.level == tracing::Level::INFO));
    assert_eq!(items[0].field_str("folder"), Some("a"));
    assert_eq!(items[0].field_str("kind"), Some("ghost"));
    assert_eq!(items[0].field_str("occasion"), Some("change"));
    let count = events_named(&events, "roots_hidden_count");
    assert_eq!(count.len(), 1);
    assert_eq!(count[0].field("count"), Some("2"));
}

#[test]
fn hidden_count_line_even_when_zero() {
    let ((), events) = capture(|| log_hidden(&[], ReportOccasion::Boot));
    assert!(events_named(&events, "root_hidden_item").is_empty());
    let count = events_named(&events, "roots_hidden_count");
    assert_eq!(count.len(), 1);
    assert_eq!(count[0].level, tracing::Level::INFO);
    assert_eq!(count[0].field("count"), Some("0"));
    assert_eq!(count[0].field_str("occasion"), Some("boot"));
}

#[test]
fn each_root_listed_and_missing_root_warns() {
    let r = resolved(&[(r"C:\a", true), (r"C:\b", false)], Vec::new(), false);
    let ((), events) = capture(|| log_roots(&r, ReportOccasion::Boot));
    let listed = events_named(&events, "root_listed");
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|e| e.level == tracing::Level::INFO));
    assert_eq!(listed[1].field("path"), Some(r"C:\b"));
    assert_eq!(listed[1].field("found"), Some("false"));
    assert_eq!(listed[1].field_str("origin"), Some("memory"));
    let missing = events_named(&events, "root_missing");
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].level, tracing::Level::WARN);
    assert_eq!(missing[0].field("path"), Some(r"C:\b"));
    assert!(events_named(&events, "root_skipped").is_empty());
    assert!(events_named(&events, "roots_memory_fell_back").is_empty());
}

#[test]
fn skips_and_fell_back_warn() {
    let skipped = vec![
        RootSkip::Empty { index: 1 },
        RootSkip::Unreadable {
            item: "rel".into(),
            reason: "relative",
        },
        RootSkip::Duplicate {
            dir: PathBuf::from(r"C:\A\"),
            kept: PathBuf::from(r"C:\a"),
        },
    ];
    let r = resolved(&[(r"C:\a", true)], skipped, true);
    let ((), events) = capture(|| log_roots(&r, ReportOccasion::Boot));
    let skips = events_named(&events, "root_skipped");
    assert_eq!(skips.len(), 3);
    assert!(skips.iter().all(|e| e.level == tracing::Level::WARN));
    assert_eq!(skips[1].field_str("reason"), Some("relative"));
    assert_eq!(skips[2].field_str("reason"), Some("duplicate"));
    let fell = events_named(&events, "roots_memory_fell_back");
    assert_eq!(fell.len(), 1);
    assert_eq!(fell[0].level, tracing::Level::WARN);
}

#[test]
fn failure_value_still_warns_skips_and_fell_back() {
    let err = RootError::ExeLocationUnavailable {
        skipped: vec![RootSkip::Unreadable {
            item: EXE_TOKEN.into(),
            reason: "exe_unavailable",
        }],
        memory_fell_back: true,
    };
    let ((), events) = capture(|| log_root_error(&err, ReportOccasion::Boot));
    let skips = events_named(&events, "root_skipped");
    assert_eq!(skips.len(), 1);
    assert_eq!(skips[0].level, tracing::Level::WARN);
    assert_eq!(skips[0].field_str("reason"), Some("exe_unavailable"));
    assert_eq!(events_named(&events, "roots_memory_fell_back").len(), 1);
}

#[test]
fn only_marked_roots_carry_user_root_origin() {
    let dirs = [r"C:\u", r"C:\e", r"C:\p"];
    let r = ResolvedRoots {
        roots: BasewareRoots::new(vec![
            BasewareRoot::user_root(PathBuf::from(dirs[0]), false),
            BasewareRoot::user_root(PathBuf::from(dirs[1]), true),
            BasewareRoot::new(PathBuf::from(dirs[2])),
        ]),
        origin: RootsOrigin::Default,
        status: dirs
            .iter()
            .map(|d| RootStatus {
                dir: PathBuf::from(d),
                found: true,
            })
            .collect(),
        skipped: Vec::new(),
        memory_fell_back: false,
    };
    let ((), events) = capture(|| log_roots(&r, ReportOccasion::Change));
    let listed = events_named(&events, "root_listed");
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].field_str("user_root"), Some("default"));
    assert_eq!(listed[1].field_str("user_root"), Some("env_var"));
    assert_eq!(listed[2].field_str("user_root"), Some(""));
}

#[test]
fn shell_hidden_one_info_line_each() {
    let h = areka_ghost::catalog_roots::ShellHidden {
        ghost: "emo2".into(),
        folder: "master".into(),
        hidden: PathBuf::from(r"C:\a\ghost\emo2\shell\master"),
        by: PathBuf::from(r"D:\repos\shell\master"),
    };
    let ((), events) = capture(|| log_shell_hidden(&[h.clone(), h]));
    let lines = events_named(&events, "shell_alias_hides_shell");
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|e| e.level == tracing::Level::INFO));
    assert_eq!(lines[0].field_str("ghost"), Some("emo2"));
    assert_eq!(lines[0].field_str("folder"), Some("master"));
    assert_eq!(lines[0].field("by"), Some(r"D:\repos\shell\master"));
}

#[test]
fn shell_id_clash_one_warn_per_pair() {
    let tmp = temp_path_kit::TempPath::under_target("roots-report-shell-clash");
    let root = tmp.child("root");
    let shell = |folder: &str, id: &str| {
        let dir = root.join("shell").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("descript.txt"),
            format!("charset,UTF-8\nid,{id}\n"),
        )
        .unwrap();
        dir
    };
    let a = shell("a", "same");
    let b = shell("b", "SAME");
    shell("c", "other");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(root.clone())]);
    for (occasion, occ) in [
        (ReportOccasion::Boot, "boot"),
        (ReportOccasion::Change, "change"),
        (ReportOccasion::Install, "install"),
    ] {
        let ((), events) = capture(|| log_shell_id_clashes(&roots, occasion));
        let warned = events_named(&events, "shared_shell_id_clash");
        assert_eq!(warned.len(), 1, "{events:?}");
        assert_eq!(warned[0].level, tracing::Level::WARN);
        assert_eq!(warned[0].field_str("id"), Some("same"));
        assert_eq!(warned[0].field("a"), Some(a.display().to_string().as_str()));
        assert_eq!(warned[0].field("b"), Some(b.display().to_string().as_str()));
        assert_eq!(warned[0].field_str("occasion"), Some(occ));
    }
    std::fs::remove_dir_all(&b).unwrap();
    let ((), events) = capture(|| log_shell_id_clashes(&roots, ReportOccasion::Boot));
    assert!(events_named(&events, "shared_shell_id_clash").is_empty());
}
