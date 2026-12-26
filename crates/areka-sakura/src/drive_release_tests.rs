//! 知らせの処理を待つ区切りを `ReleaseWait` で解く檻。
//!
//! 台本 `\![move,--X=10,--time=300,--event=OnX]あ\e` は、移動の合図の後ろの 300 ms に区切りを置く。
//! 合うトークの解きは区切りを解き、続きを解いた時刻から配る。違うトークの解きは捨てて記録する。

use super::test_support::*;
use super::*;
use areka_talk::TalkId;
use dola::cue::CueCommand;
use dola::time::testing::at_ms;

const RELEASE_SCRIPT: &str = r"\![move,--X=10,--time=300,--event=OnX]あ\e";

fn text_cues(sink: &RecordingSink) -> Vec<(String, TimePoint)> {
    sink.records()
        .lock()
        .unwrap()
        .iter()
        .filter_map(|cue| match &cue.command {
            CueCommand::Text(text) => Some((text.clone(), cue.fire_time)),
            _ => None,
        })
        .collect()
}

fn driver_at_release_barrier(
    talk_id: TalkId,
) -> (
    SoleTalk<TalkNotice>,
    std::sync::mpsc::Receiver<TalkNotice>,
    RecordingSink,
) {
    let sink = RecordingSink::new();
    let (mut driver, rx) = driver(one_sink(sink.clone()), None);
    let _ = driver.handle(SakuraMsg::Start(StartTalk::new(talk_id, RELEASE_SCRIPT)));
    let _ = driver.handle(SakuraMsg::Tick(at_ms(0)));
    let _ = driver.handle(SakuraMsg::Tick(at_ms(1000)));
    assert!(
        text_cues(&sink).is_empty(),
        "区切りで止まっている間は後ろの字を配らない"
    );
    (driver, rx, sink)
}

#[test]
fn release_wait_for_current_talk_resumes_from_release_time() {
    let talk_id = TalkId(901);
    let (mut driver, rx, sink) = driver_at_release_barrier(talk_id);

    let flow = driver.handle(SakuraMsg::ReleaseWait {
        talk_id,
        at: at_ms(1000),
    });

    assert!(flow.is_continue());
    assert_eq!(
        text_cues(&sink),
        vec![("あ".to_string(), at_ms(1000))],
        "解いた時刻に区切りの台本の時刻を当て、続きを配る"
    );
    assert!(dones(&rx).is_empty());
}

#[test]
fn release_wait_for_other_talk_is_discarded_and_logged() {
    let talk_id = TalkId(902);
    let (mut driver, rx, sink) = driver_at_release_barrier(talk_id);

    let (flow, events) = log_capture_kit::capture(|| {
        driver.handle(SakuraMsg::ReleaseWait {
            talk_id: TalkId(1),
            at: at_ms(1000),
        })
    });

    assert!(flow.is_continue());
    assert!(
        text_cues(&sink).is_empty(),
        "古いトークの解きでは区切りは解けない"
    );
    assert_eq!(
        events
            .iter()
            .filter(|ev| ev.level == tracing::Level::DEBUG
                && ev.field_str("event") == Some("release_wait_stale"))
            .count(),
        1,
        "{events:?}"
    );

    let _ = driver.handle(SakuraMsg::Tick(at_ms(5000)));
    assert!(text_cues(&sink).is_empty(), "捨てた後も区切りで待ち続ける");
    assert!(dones(&rx).is_empty());
}
