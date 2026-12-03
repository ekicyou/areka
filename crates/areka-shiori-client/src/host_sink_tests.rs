use log_capture_kit::CapturedEvent;
use shiori4_host::protocol::{self, REASON_FORBIDDEN};
use tracing::Level;

use super::{HostRequestSink, RejectingHostSink};

fn sink_events(events: &[CapturedEvent], target: &str) -> Vec<CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == target)
        .cloned()
        .collect()
}

#[test]
fn request_is_rejected_with_400_and_the_upstream_forbidden_body() {
    let expected = protocol::rejection_response(Some(REASON_FORBIDDEN));

    let (answer, events) =
        log_capture_kit::capture(|| RejectingHostSink.request("ID: getproperty\r\n"));

    assert_eq!(answer.status, 400);
    assert_eq!(answer.status, expected.status);
    assert_eq!(answer.body, expected.body.to_str_lossy());
    assert!(answer.body.contains("forbidden"), "{}", answer.body);
    let recs: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("host_request_rejected"))
        .collect();
    assert_eq!(recs.len(), 1, "{events:?}");
    assert_eq!(recs[0].level, Level::DEBUG);
}

#[test]
fn post_leaves_one_warn_record_holding_the_original_text() {
    let ((), events) = log_capture_kit::capture(|| RejectingHostSink.post("ID: x\r\n".to_owned()));

    let recs = sink_events(&events, "shiori4-host");
    assert_eq!(recs.len(), 1, "{events:?}");
    assert_eq!(recs[0].level, Level::WARN);
    assert_eq!(recs[0].field_str("event"), Some("host_post_unhandled"));
    assert_eq!(recs[0].field_str("post"), Some("ID: x\r\n"));
}

#[test]
fn log_maps_the_level_to_one_record_on_the_shiori4_host_target() {
    let cases = [
        (1, Level::ERROR),
        (2, Level::WARN),
        (3, Level::INFO),
        (4, Level::DEBUG),
        (0, Level::INFO),
        (5, Level::INFO),
        (-1, Level::INFO),
    ];
    for (level, expected) in cases {
        let ((), events) =
            log_capture_kit::capture(|| RejectingHostSink.log(level, "hello from shiori"));

        let recs = sink_events(&events, "shiori4-host");
        assert_eq!(recs.len(), 1, "level {level}: {events:?}");
        assert_eq!(recs[0].level, expected, "level {level}");
        assert!(
            recs[0].message().contains("hello from shiori"),
            "level {level}: {:?}",
            recs[0]
        );
    }
}

#[test]
fn shiori_response_converts_to_the_answer_with_the_same_status_and_body() {
    let answer = super::HostAnswer::from(protocol::getproperty_response(Some("Name")));

    assert_eq!(answer.status, 200);
    assert!(answer.body.contains("Name"), "{}", answer.body);
    assert_eq!(
        super::HostAnswer::from(protocol::getproperty_response(None)).status,
        204
    );
}
