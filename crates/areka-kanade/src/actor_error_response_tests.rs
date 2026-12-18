//! エラー応答の写しの檻。
//!
//! 送出点 `round_trip_request` を直接呼び、SHIORI が返した失敗を呼出の種別ごとにどう写すかを
//! 固定する: エラー応答は GET なら NoContent・NOTIFY なら Notified（記録 1 件）、他の失敗は
//! そのまま Failed（記録なし）。GET 側を取り違えて Notified にすると、OnClose のエラー応答で
//! 閉じる相が進まなくなるので、GET と NOTIFY の両方をここで見る。
//!
//! 往復は呼出スレッドで同期に走るので、記録はスレッドローカルの捕捉窓で拾える。

use super::tests::{fake_shiori, get, probe_get_call};
use super::*;
use crate::schedule::log_capture::{CapturedEvent, capture};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use tracing::Level;

/// テスト用 NOTIFY 呼出（`OnInitialize`・許可表にある固定 ID）。
fn probe_notify_call() -> ShioriCall {
    ShioriCall::Notify {
        id: EventId::Static("OnInitialize"),
        references: Vec::new(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    }
}

/// 1 件の Request を受け、`failure` を返す偽の shiori を立てて `call` を往復させる。
/// 戻り値は写したあとの応答と、テストスレッドで捕えた記録。
fn round_trip_with_failure(
    call: ShioriCall,
    failure: ShioriFailure,
) -> (ShioriOutcome, Vec<CapturedEvent>) {
    let (shiori_tx, helper) = fake_shiori(ShioriOutcome::Failed(failure));
    let mut outcome: Option<ShioriOutcome> = None;
    let events = capture(|| {
        outcome = Some(round_trip_request(&shiori_tx, call));
    });
    drop(shiori_tx);
    helper.join().expect("fake shiori thread");
    (outcome.expect("round_trip_request returns"), events)
}

/// 捕えた記録のうち `shiori_error_response`（kanade の WARN）の件数。
fn error_response_records(events: &[CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| {
            e.target == "kanade"
                && e.level == Level::WARN
                && e.event.as_deref() == Some("shiori_error_response")
        })
        .count()
}

#[test]
fn error_response_to_get_becomes_no_content_with_one_record() {
    let (outcome, events) = round_trip_with_failure(
        probe_get_call(),
        ShioriFailure::Shiori("500 Internal Server Error".into()),
    );
    assert!(
        matches!(outcome, ShioriOutcome::NoContent),
        "GET のエラー応答は返事なし（NoContent）に写るはず"
    );
    assert_eq!(error_response_records(&events), 1, "記録は 1 往復に 1 件");
}

#[test]
fn error_response_to_notify_becomes_notified_with_one_record() {
    let (outcome, events) = round_trip_with_failure(
        probe_notify_call(),
        ShioriFailure::Shiori("400 Bad Request".into()),
    );
    assert!(
        matches!(outcome, ShioriOutcome::Notified),
        "NOTIFY のエラー応答は通知済み（Notified）に写るはず"
    );
    assert_eq!(error_response_records(&events), 1, "記録は 1 往復に 1 件");
}

#[test]
fn other_failures_stay_failed_without_error_response_record() {
    for call in [probe_get_call(), probe_notify_call()] {
        let (outcome, events) =
            round_trip_with_failure(call, ShioriFailure::Ipc("helper gone".into()));
        assert!(
            matches!(outcome, ShioriOutcome::Failed(ShioriFailure::Ipc(_))),
            "エラー応答以外の失敗は Failed のまま（Fault の判断は運行表に残す）"
        );
        assert_eq!(
            error_response_records(&events),
            0,
            "エラー応答以外では shiori_error_response を出さない"
        );
    }
}

/// 偽の shiori が受けた名前と Reference（送られなければ None）。
pub(super) type Sent = Option<(String, Vec<String>)>;

/// 1 件の Request を受け、送られた名前と Reference を控えて `NoContent` を返す偽の shiori を立てて
/// `call` を往復させる。戻り値は応答・偽の shiori が受けた中身（送られなければ None）・捕えた記録。
pub(super) fn round_trip_recording(call: ShioriCall) -> (ShioriOutcome, Sent, Vec<CapturedEvent>) {
    let (shiori_tx, helper) = fake_shiori(ShioriOutcome::NoContent);
    let mut outcome: Option<ShioriOutcome> = None;
    let events = capture(|| {
        outcome = Some(round_trip_request(&shiori_tx, call));
    });
    drop(shiori_tx);
    let sent = helper.join().expect("fake shiori thread").map(|call| {
        let (ShioriCall::Get { id, references, .. } | ShioriCall::Notify { id, references, .. }) =
            call;
        (id.as_str().to_string(), references)
    });
    (outcome.expect("round_trip_request returns"), sent, events)
}

/// 外から頼まれた名前（`EventId::Sstp`）の GET。
fn probe_sstp_call(event: &str, references: &[&str]) -> ShioriCall {
    get(
        EventId::Sstp(
            event.to_string(),
            crate::request_origin::RequestOrigin::MCP_NOTIFY,
        ),
        references,
    )
}

/// 送出の檻の `EventId::Sstp` の受理: 検査を満たす名前は
/// 許可の表にも `On` 接頭にも依らず逐語で送られ、警告もエラーも出ない。スケジューラ起源の
/// 恒久禁止（`OnTalk`）も効かない。
#[test]
fn sstp_origin_valid_name_is_sent_verbatim_without_warning() {
    for (event, references) in [
        ("OnTalk", vec![]),
        ("UserDefined", vec!["a\u{1}b", "\tx"]),
        ("OnMenuExec", vec!["", "r1"]),
    ] {
        let (outcome, sent, events) = round_trip_recording(probe_sstp_call(event, &references));
        assert!(
            matches!(outcome, ShioriOutcome::NoContent),
            "{event:?} は送られて偽の shiori の応答が返るはず"
        );
        assert_eq!(
            sent,
            Some((
                event.to_string(),
                references.iter().map(|r| r.to_string()).collect()
            )),
            "名前と Reference は逐語で送られるはず"
        );
        assert!(
            !events
                .iter()
                .any(|e| e.level == Level::WARN || e.level == Level::ERROR),
            "{event:?} の送出は警告もエラーも出さない（要件 2.1）"
        );
    }
}

/// 検査を破る `EventId::Sstp`（名前か Reference に CR・LF・NUL・空の名前）は送らず、ほかの許可外の名前と同じ
/// `error!`（`event_id_not_allowed`）＋`Failed(Internal)` になる。
#[test]
fn sstp_origin_invalid_name_or_reference_is_not_sent_and_logs_error() {
    for (event, references) in [
        ("On\rX", vec![]),
        ("On\nX", vec![]),
        ("On\0X", vec![]),
        ("", vec![]),
        ("  ", vec![]),
        ("OnX", vec!["a\rb"]),
        ("OnX", vec!["a\nb"]),
        ("OnX", vec!["a\0b"]),
    ] {
        let (outcome, sent, events) = round_trip_recording(probe_sstp_call(event, &references));
        assert!(
            matches!(outcome, ShioriOutcome::Failed(ShioriFailure::Internal(_))),
            "{event:?}／{references:?} は Failed(Internal) に写るはず"
        );
        assert_eq!(sent, None, "{event:?}／{references:?} は送られてはならない");
        assert!(
            events.iter().any(|e| e.target == "kanade"
                && e.level == Level::ERROR
                && e.event.as_deref() == Some("event_id_not_allowed")),
            "{event:?}／{references:?} は event_id_not_allowed の error! を残すはず"
        );
        assert!(
            !events.iter().any(|e| e.level == Level::WARN),
            "{event:?}／{references:?} は取り除く前の生の値で断る（取り除きの WARN を出さない）"
        );
    }
}

/// 完了の知らせは名前が固定なので、許可の表に無くても送出の檻を通る。
#[test]
fn host_complete_passes_the_cage_without_the_allow_list() {
    let call = get(
        EventId::HostComplete(vec![("Tag".to_string(), "t".to_string())]),
        &["SEND", "completed"],
    );
    let (outcome, sent, events) = round_trip_recording(call);
    assert!(matches!(outcome, ShioriOutcome::NoContent));
    assert_eq!(
        sent,
        Some((
            "OnHostComplete".to_string(),
            vec!["SEND".to_string(), "completed".to_string()]
        ))
    );
    assert!(
        !events
            .iter()
            .any(|e| e.level == Level::WARN || e.level == Level::ERROR),
        "{events:#?}"
    );
}

/// 偽の shiori に `reply` を返させて往復し、畳んだ印を読む。
fn folded_of(call: ShioriCall, reply: ShioriOutcome) -> (ShioriOutcome, Option<Folded>) {
    let (shiori_tx, helper) = fake_shiori(reply);
    let result = round_trip_folding(&shiori_tx, call);
    drop(shiori_tx);
    helper.join().expect("fake shiori thread");
    result
}

#[test]
fn folded_error_response_carries_its_status_only_for_the_numbered_arm() {
    for (call, folded_to) in [
        (probe_get_call(), "NoContent"),
        (probe_notify_call(), "Notified"),
    ] {
        let numbered = ShioriFailure::Status {
            status: 400,
            detail: "SHIORI error status 400".into(),
        };
        let (outcome, folded) = folded_of(call, ShioriOutcome::Failed(numbered));
        assert!(
            matches!(outcome, ShioriOutcome::NoContent | ShioriOutcome::Notified),
            "{folded_to}"
        );
        assert_eq!(folded, Some(Folded { status: Some(400) }), "{folded_to}");
        let first = first_reply_of(&outcome, folded);
        assert!(
            matches!(
                first,
                FirstReply::NoReply {
                    folded: Some(Folded { status: Some(400) })
                }
            ),
            "最初の返事の控えが番号を持つ: {first:?}"
        );
    }

    let (outcome, folded) = folded_of(
        probe_notify_call(),
        ShioriOutcome::Failed(ShioriFailure::Shiori("malformed".into())),
    );
    assert!(matches!(outcome, ShioriOutcome::Notified));
    assert_eq!(
        folded,
        Some(Folded { status: None }),
        "番号の無いエラー応答"
    );

    for reply in [
        ShioriOutcome::NoContent,
        ShioriOutcome::Failed(ShioriFailure::Ipc("helper gone".into())),
    ] {
        let (_, folded) = folded_of(probe_get_call(), reply);
        assert_eq!(folded, None, "畳んでいない往復に印は付かない");
    }
}
