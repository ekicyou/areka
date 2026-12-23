use std::rc::Rc;

use areka_reactor::{RuntimeVersion, StartFailure, UnavailableReason};
use areka_session::alert::{self, YesNo};
use areka_session::readme::os_port::{OsCall, OsPort, Verb};
use log_capture_kit::capture;

use super::{DOWNLOAD_URL, add_guide, dialog_suppressed, guide_text, guide_wanted, run_guide};
use crate::menu::captions::CaptionMap;
use crate::menu::plan::{self, MenuPlan, PlanEntry};
use crate::menu::reactor_show::FallbackReason;
use crate::menu::{Frame, ItemBody, MenuItem};

const TAIL: &str = "Windows App Runtime（2.6.4 以上）を入れていただければ、メニューは Windows 11 らしい装いになって、設定の画面なども使えるようになりますの。入れた後は、areka を起動し直してくださいましね。

ダウンロードのページ（Microsoft）をお開きになりますこと？
ページでは、お使いのパソコンに合う「Windows App Runtime」のインストーラー（ふつうは x64）をお選びなさいな。

……べ、別に、入れてほしくて申し上げているわけではありませんのよ？";

#[test]
fn text_when_runtime_is_missing() {
    let (title, body) = guide_text(&UnavailableReason::RuntimeMissing);
    assert_eq!(title, "Windows App Runtime が入っておりませんわ");
    assert_eq!(
        body,
        format!(
            "あら、このパソコンには Windows App Runtime が入っておりませんのね。ですから右クリックメニューは、ひとまず簡易表示でお出ししておりますわ。\n\n{TAIL}"
        )
    );
}

#[test]
fn text_when_runtime_is_too_old_shows_found_version() {
    let found = RuntimeVersion([1, 7, 3, 9]);
    let (title, body) = guide_text(&UnavailableReason::RuntimeTooOld { found });
    assert_eq!(title, "Windows App Runtime の版が古うございますわ");
    assert_eq!(
        body,
        format!(
            "あら、このパソコンの Windows App Runtime（1.7.3）は、少々古うございますわね。ですから右クリックメニューは、ひとまず簡易表示でお出ししておりますわ。\n\n{TAIL}"
        )
    );
}

struct FakeOs {
    calls: Vec<OsCall>,
    result: Result<(), u32>,
}

impl FakeOs {
    fn new(result: Result<(), u32>) -> Self {
        Self {
            calls: Vec::new(),
            result,
        }
    }
}

impl OsPort for FakeOs {
    fn shell_execute(&mut self, call: &OsCall) -> Result<(), u32> {
        self.calls.push(call.clone());
        self.result
    }

    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }
}

fn open_failures(events: &[log_capture_kit::CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| {
            e.field_str("event") == Some("runtime_guide_open_failed")
                && e.level == tracing::Level::ERROR
        })
        .count()
}

#[test]
fn yes_opens_the_download_page_once() {
    let mut os = FakeOs::new(Ok(()));
    let mut asked = Vec::new();
    let ((), events) = capture(|| {
        run_guide(
            &UnavailableReason::RuntimeMissing,
            |t, b| {
                asked.push((t.to_owned(), b.to_owned()));
                YesNo::Yes
            },
            &mut os,
        )
    });
    assert_eq!(asked, vec![guide_text(&UnavailableReason::RuntimeMissing)]);
    assert_eq!(os.calls.len(), 1);
    assert_eq!(os.calls[0].verb, Verb::Open);
    assert_eq!(os.calls[0].file, DOWNLOAD_URL);
    assert_eq!(
        DOWNLOAD_URL,
        "https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads"
    );
    assert_eq!(open_failures(&events), 0);
}

#[test]
fn no_and_unavailable_do_not_open() {
    for answer in [YesNo::No, YesNo::Unavailable] {
        let mut os = FakeOs::new(Ok(()));
        run_guide(&UnavailableReason::RuntimeMissing, |_, _| answer, &mut os);
        assert!(os.calls.is_empty(), "{answer:?}");
    }
}

#[test]
fn suppressed_dialog_is_treated_as_no() {
    let mut os = FakeOs::new(Ok(()));
    run_guide(
        &UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([2, 0, 0, 0]),
        },
        |t, b| alert::ask_yes_no(t, b, true),
        &mut os,
    );
    assert!(os.calls.is_empty());
}

#[test]
fn open_failure_leaves_one_error() {
    let mut os = FakeOs::new(Err(2));
    let ((), events) = capture(|| {
        run_guide(
            &UnavailableReason::RuntimeMissing,
            |_, _| YesNo::Yes,
            &mut os,
        )
    });
    assert_eq!(os.calls.len(), 1);
    assert_eq!(open_failures(&events), 1);
}

#[test]
fn test_runs_never_show_the_dialog() {
    assert!(dialog_suppressed());
}

fn every_unavailable_reason() -> Vec<UnavailableReason> {
    let mut all = vec![
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 0, 0, 0]),
        },
        UnavailableReason::EndedWhileRunning,
    ];
    for failure in [
        StartFailure::RuntimeCheckFailed,
        StartFailure::NotificationAreaMissing,
        StartFailure::NotifyIconUnavailable,
        StartFailure::EntryFailed,
        StartFailure::TimedOut,
        StartFailure::AlreadyStarted,
    ] {
        all.push(UnavailableReason::StartFailed(failure));
    }
    all
}

fn wants_guide(reason: &UnavailableReason) -> bool {
    match reason {
        UnavailableReason::RuntimeMissing | UnavailableReason::RuntimeTooOld { .. } => true,
        UnavailableReason::StartFailed(_) | UnavailableReason::EndedWhileRunning => false,
    }
}

#[test]
fn guide_is_wanted_only_for_missing_or_too_old_runtime() {
    assert!(guide_wanted(&FallbackReason::Unavailable(
        UnavailableReason::RuntimeMissing
    )));
    assert!(guide_wanted(&FallbackReason::Unavailable(
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 0, 0, 0]),
        }
    )));
}

#[test]
fn guide_is_not_wanted_for_other_reasons() {
    assert!(!guide_wanted(&FallbackReason::DisplayFailed));
    assert!(!guide_wanted(&FallbackReason::NoReactorDesk));
    for reason in every_unavailable_reason() {
        assert_eq!(
            guide_wanted(&FallbackReason::Unavailable(reason.clone())),
            wants_guide(&reason),
            "{reason:?}"
        );
    }
}

fn leaf(label: &str) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(|_, _| {})),
    }
}

fn fixture() -> MenuPlan {
    plan::build(
        vec![
            (
                Frame::Ghost,
                MenuItem {
                    body: ItemBody::Submenu(vec![leaf("さくら"), leaf("うにゅう"), leaf("まゆら")]),
                    ..leaf("ゴースト")
                },
            ),
            (Frame::GhostSwap, leaf("交代モード")),
            (Frame::Close, leaf("終了")),
        ],
        &CaptionMap::default(),
    )
}

fn max_id(plan: &MenuPlan) -> u32 {
    (1..)
        .take_while(|&id| plan.action(id).is_some())
        .last()
        .expect("項目がある")
}

#[test]
fn fixture_max_id_differs_from_top_level_count() {
    let plan = fixture();
    assert_eq!(max_id(&plan), 5);
    assert_eq!(plan.entries.len(), 4);
}

#[test]
fn add_guide_puts_the_guide_item_then_a_separator_first() {
    let guide_id = max_id(&fixture()) + 1;
    let plan = add_guide(fixture(), UnavailableReason::RuntimeMissing);
    assert_eq!(
        plan.entries[0],
        PlanEntry::Item {
            icon: None,
            id: guide_id,
            label: "Windows App Runtime のご案内...".to_owned(),
            enabled: true,
            checked: false,
        }
    );
    assert_eq!(plan.entries[1], PlanEntry::Separator);
    assert_eq!(plan.entries.len(), fixture().entries.len() + 2);
    assert_eq!(plan.item_count(), fixture().item_count() + 1);
    let (frame, _) = plan.action(guide_id).expect("案内の項目の動作");
    assert_eq!(frame, Frame::Info);
}

#[test]
fn add_guide_leaves_the_other_items_untouched() {
    let before = fixture();
    let entries_before = fixture().entries;
    let ids = 1..=max_id(&before);
    let actions_before: Vec<_> = ids
        .clone()
        .map(|id| before.action(id).expect("before"))
        .collect();
    let after = add_guide(before, UnavailableReason::RuntimeMissing);
    assert_eq!(after.entries[2..], entries_before[..]);
    for (id, (bf, ba)) in ids.zip(actions_before) {
        let (af, aa) = after.action(id).expect("after");
        assert_eq!(bf, af, "{id}");
        assert!(Rc::ptr_eq(&ba, &aa), "{id}");
    }
}
