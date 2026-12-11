use areka_reactor::{RuntimeVersion, UnavailableReason};
use areka_session::alert::{self, YesNo};
use areka_session::readme::os_port::{OsCall, OsPort, Verb};
use log_capture_kit::capture;

use super::{DOWNLOAD_URL, dialog_suppressed, guide_text, run_guide};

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
