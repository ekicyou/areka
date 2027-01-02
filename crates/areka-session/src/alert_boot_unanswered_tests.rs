//! 動いている areka が答えないことの告知の文面の決定論テスト。
//!
//! 画面は出さない（`raise` は必ず `suppressed = true` で呼ぶ）。

use std::path::PathBuf;

use log_capture_kit::capture;

use super::*;
use crate::boot_guard::enter::{GaveUpWhy, RefusedWhy, SilentWhy};

const NO_ANSWER: &str = "10 秒待っても、動いている areka から答えがありませんでした。";

fn dir() -> PathBuf {
    PathBuf::from(r"C:\areka-alert-tests\profile\areka")
}

fn scene(maybe_accepted: bool) -> AlertScene {
    AlertScene::BootUnanswered {
        profile_dir: dir(),
        reason: NO_ANSWER.to_owned(),
        maybe_accepted,
    }
}

fn body(extra: &[&str]) -> String {
    let head = [
        "もう動いている areka が答えないので、起動をやめました。".to_owned(),
        format!("記憶の置き場: {}", dir().display()),
        format!("理由: {NO_ANSWER}"),
    ];
    let fix = "直し方: 動いている areka を終了してから、もう 1 度起動してください。見つからないときは、タスク マネージャーで、コマンド ラインに --mcp-bridge の付いていない areka.exe を終了してください。";
    head.into_iter()
        .chain(extra.iter().map(|line| (*line).to_owned()))
        .chain([fix.to_owned()])
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_give_up_reason_has_its_sentence() {
    let silent = GaveUpWhy::Silent;
    let cases = [
        (silent(SilentWhy::NoDoor), NO_ANSWER),
        (silent(SilentWhy::Busy), NO_ANSWER),
        (silent(SilentWhy::TimedOut), NO_ANSWER),
        (silent(SilentWhy::Broken(232)), NO_ANSWER),
        (
            silent(SilentWhy::NotPicked),
            "動いている areka が固まっていて、頼みを受け取れません。",
        ),
        (
            silent(SilentWhy::Denied),
            "動いている areka につなげません。管理者として起動した areka が動いているかもしれません。",
        ),
        (
            GaveUpWhy::StillClosing,
            "動いている areka が、40 秒待っても終わりませんでした。",
        ),
        (
            GaveUpWhy::Refused(RefusedWhy::TooLong { bytes: 2_000_000 }),
            "渡す頼みが長すぎます（1 MiB まで）。--install の NAR を減らしてください。",
        ),
        (
            GaveUpWhy::Refused(RefusedWhy::Malformed),
            "動いている areka が、頼みを読めませんでした。",
        ),
        (
            GaveUpWhy::Refused(RefusedWhy::Version { theirs: Some(2) }),
            "動いている areka と版が違うので、頼みを渡せませんでした。",
        ),
    ];
    for (why, sentence) in cases {
        assert_eq!(unanswered_reason(&why), sentence);
    }
}

#[test]
fn title_and_body_without_the_extra_sentence() {
    let (title, text) = alert_text(&scene(false));
    assert_eq!(title, "areka を起動できません");
    assert_eq!(text, body(&[]));
}

#[test]
fn the_extra_sentence_follows_the_reason_when_maybe_accepted() {
    let (_, text) = alert_text(&scene(true));
    assert_eq!(
        text,
        body(&["渡した頼みは、動いている areka が後で扱うかもしれません。"])
    );
}

#[test]
fn suppressed_raise_only_logs_the_alert() {
    let ((), events) = capture(|| raise(&scene(false), true));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::ERROR);
    assert_eq!(events[0].field_str("event"), Some("alert"));
    assert_eq!(events[0].field("suppressed"), Some("true"));
    assert_eq!(events[0].field_str("body"), Some(body(&[]).as_str()));
}
