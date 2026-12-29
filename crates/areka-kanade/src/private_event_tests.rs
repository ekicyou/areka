//! 中身を記録に出さないことの檻（実際に記録を書く `round_trip_raw` を通し、`trace` まで集めて調べる）。

use std::sync::mpsc;

use crate::actor::round_trip_raw;
use crate::msg::{EventId, ShioriCall, ShioriOutcome};
use crate::request_origin::RequestOrigin;
use crate::schedule::events::{SourceEvent, on_translate, on_translate_sstp};
use crate::schedule::log_capture::{CapturedEvent, capture};
use crate::status::{ExecutionSnapshot, ExecutionStatus};

const MARK: &str = "ひみつの目印";

/// 記録の `references` を省くイベントの全部（一覧を写して持ち、実装の表の欠けを赤にする）。
const OMITTED: [&str; 5] = [
    "OnOSNotification",
    "OnBalloonTimeout",
    "OnBalloonClose",
    "OnBalloonBreak",
    "OnChoiceTimeout",
];

/// 1 回送り、集めた記録を返す。受け手が居ないので、送れなかったときの記録も入る。
fn sent(call: ShioriCall) -> Vec<CapturedEvent> {
    let (shiori, receiver) = mpsc::channel();
    drop(receiver);
    capture(|| {
        assert!(matches!(
            round_trip_raw(&shiori, call),
            ShioriOutcome::Failed(_)
        ));
    })
}

fn no_status() -> ExecutionStatus {
    ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE)
}

fn get(id: &'static str, references: &[&str]) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static(id),
        references: references.iter().map(|r| r.to_string()).collect(),
        status: no_status(),
    }
}

fn translate_of(id: &'static str, script: &str, references: &[&str]) -> ShioriCall {
    on_translate(
        script,
        &SourceEvent {
            id: EventId::Static(id),
            references: references.iter().map(|r| r.to_string()).collect(),
        },
        no_status(),
    )
}

/// `shiori_request` の 1 件の `references` の字面。
fn logged_references(events: &[CapturedEvent]) -> &str {
    let requests: Vec<_> = events
        .iter()
        .filter(|e| e.event.as_deref() == Some("shiori_request"))
        .collect();
    assert_eq!(requests.len(), 1, "送出の記録は 1 件: {events:?}");
    &requests[0].fields["references"]
}

#[test]
fn private_content_never_reaches_any_record() {
    // 改行は、掃除の警告の行も一緒に調べるために入れる。
    let marked = format!("{MARK}\n");
    for id in OMITTED {
        for call in [
            get(id, &[&marked, &marked, &marked]),
            translate_of(id, &marked, &[&marked, &marked]),
        ] {
            let events = sent(call);
            assert_eq!(logged_references(&events), "\"（省略）\"", "{id}");
            assert!(!format!("{events:?}").contains(MARK), "{id}: {events:?}");
        }
    }
}

#[test]
fn other_events_are_recorded_with_their_references() {
    let events = sent(get("OnKeyPress", &["a", "", "\"あ\""]));
    assert_eq!(logged_references(&events), r#"["a", "", "\"あ\""]"#);

    let events = sent(translate_of("OnBoot", "\\h挨拶\\e", &["OnOSNotification"]));
    let ShioriCall::Get { references, .. } =
        translate_of("OnBoot", "\\h挨拶\\e", &["OnOSNotification"])
    else {
        unreachable!("OnTranslate は GET")
    };
    assert_eq!(logged_references(&events), format!("{references:?}"));

    let events = sent(on_translate_sstp(
        "\\h外\\e",
        RequestOrigin::for_translated(&EventId::Static("OnBoot")),
        no_status(),
    ));
    assert_eq!(
        logged_references(&events),
        r#"["\\h外\\e", "sstp-send,owned"]"#
    );
}
