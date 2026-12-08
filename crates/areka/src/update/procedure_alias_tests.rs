//! エイリアス由来の対象を断る手続きの兄弟テスト。
//!
//! 偽の口で回す（エンジンは呼ばない・ネットへ出ない）。イベント名は綴りで書く。

use std::path::Path;

use tracing::Level;

use super::procedure_test_support::{
    Call, FakePorts, GHOST_URL, SHELL_URL, order, run, script_changed, script_none, spec,
};
use super::{Raised, run_order};
use crate::session_tests::events_named;
use crate::update::refs::TargetEnd;
use crate::update::{SummaryKind, TargetKind, TargetSpec, UpdateReason};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn absolute(dir: &Path) -> String {
    std::path::absolute(dir)
        .expect("相対のフォルダを絶対にできる")
        .display()
        .to_string()
}

fn alias(kind: TargetKind, name: &str, homeurl: Option<&str>) -> TargetSpec {
    TargetSpec {
        alias: true,
        ..spec(kind, name, homeurl)
    }
}

fn readonly() -> TargetEnd {
    TargetEnd::Failed {
        word: "readonly".to_owned(),
        file: None,
    }
}

/// エイリアスのゴーストは通信せず `OnUpdateBegin` → `OnUpdateFailure(readonly)`、総括は `NG`＋`readonly`。
#[test]
fn alias_ghost_is_refused_without_engine_and_summary_says_readonly() {
    let ports = FakePorts::new([]);
    let target = alias(TargetKind::Ghost, "emo2", Some(GHOST_URL));
    let order = order(
        vec![target.clone()],
        UpdateReason::Manual,
        SummaryKind::ResultEx,
    );
    let (end, events) = run(&order, &ports);

    assert!(
        !ports
            .calls()
            .iter()
            .any(|c| matches!(c, Call::RunEngine { .. } | Call::Reload(..))),
        "{:?}",
        ports.calls()
    );
    let raised = ports.raised();
    let ids: Vec<&str> = raised.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        [
            "OnUpdateProcessExec",
            "OnUpdateBegin",
            "OnUpdateFailure",
            "OnUpdateResultEx"
        ]
    );
    assert_eq!(
        raised[1].1,
        s(&["emo2", &absolute(&target.dir), "", "ghost", "manual"])
    );
    assert_eq!(raised[2].1, s(&["readonly", "", "", "ghost", "manual"]));
    assert_eq!(raised[3].1, s(&["emo2\u{1}ghost\u{1}NG\u{1}readonly"]));
    assert_eq!(end.ends, vec![readonly()]);
    assert!(end.summarised);
    assert!(!end.reload_requested);

    let refused = events_named(&events, "update_target_refused_alias");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].level, Level::INFO);
    assert_eq!(refused[0].field_str("kind"), Some("ghost"));
    assert_eq!(refused[0].field("name"), Some("emo2"));
    assert_eq!(refused[0].field_str("reason"), Some("alias"));
    assert!(events_named(&events, "update_target_begin").is_empty());
}

/// 更新先が無くても、エイリアスの対象は飛ばさずに断る（断りは `homeurl` の確かめより前）。
#[test]
fn alias_without_homeurl_is_refused_not_skipped() {
    let ports = FakePorts::new([]);
    let order = order(
        vec![alias(TargetKind::Balloon, "kaku", None)],
        UpdateReason::Script,
        SummaryKind::Result,
    );
    let (end, events) = run(&order, &ports);

    assert_eq!(
        ports.raised_ids(),
        [
            "OnUpdateOtherBegin",
            "OnUpdateOtherFailure",
            "OnUpdateResult"
        ]
    );
    assert_eq!(
        ports.raised()[1].1,
        s(&["readonly", "", "", "balloon", "script"])
    );
    assert_eq!(end.ends, vec![readonly()]);
    assert!(events_named(&events, "update_target_skipped").is_empty());
}

/// 同じ一回のほかの対象は今どおり更新し、総括は両方を載せる。
#[test]
fn other_targets_in_the_same_order_still_update() {
    let ports = FakePorts::new([script_none(), script_changed()]);
    let order = order(
        vec![
            spec(TargetKind::Shell, "master", Some(SHELL_URL)),
            alias(TargetKind::Shell, "dev", Some(SHELL_URL)),
            spec(TargetKind::Ghost, "emo2", Some(GHOST_URL)),
        ],
        UpdateReason::Script,
        SummaryKind::ResultEx,
    );
    let (end, _) = run(&order, &ports);

    let engines: Vec<String> = ports
        .calls()
        .into_iter()
        .filter_map(|c| match c {
            Call::RunEngine { target, .. } => Some(target.display().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(engines, ["root/master", "root/emo2"]);
    assert_eq!(
        end.ends,
        vec![TargetEnd::Unchanged, readonly(), TargetEnd::Changed(2)]
    );

    let ids = ports.raised_ids();
    let dev_begin = ids
        .iter()
        .rposition(|id| *id == "OnUpdateOtherBegin")
        .expect("dev の始まり");
    assert_eq!(ids[dev_begin + 1], "OnUpdateOtherFailure");
    assert_eq!(ids[dev_begin + 2], "OnUpdateBegin");

    let tails = ports.reload_tails();
    assert_eq!(tails.len(), 1, "{:?}", ports.calls());
    let last = tails[0].last().expect("総括");
    assert_eq!(last.0, "OnUpdateResultEx");
    assert_eq!(
        last.1,
        s(&[
            "master\u{1}shell\u{1}OK\u{1}0",
            "dev\u{1}shell\u{1}NG\u{1}readonly",
            "emo2\u{1}ghost\u{1}OK\u{1}2",
        ])
    );
}

/// 断りの `Begin` でゴーストが居なくなったら、今どおり途中でやめる。
#[test]
fn closed_on_refusal_begin_abandons() {
    let mut ports = FakePorts::new([]);
    ports.replies.insert("OnUpdateBegin", Raised::Closed);
    let order = order(
        vec![
            alias(TargetKind::Ghost, "emo2", Some(GHOST_URL)),
            spec(TargetKind::Shell, "master", Some(SHELL_URL)),
        ],
        UpdateReason::Script,
        SummaryKind::Result,
    );
    let end = run_order(&order, &ports);

    assert_eq!(ports.raised_ids(), ["OnUpdateBegin"]);
    assert_eq!(end.ends, vec![TargetEnd::Abandoned]);
    assert!(!end.summarised);
}
