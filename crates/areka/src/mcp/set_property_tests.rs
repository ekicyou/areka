//! `set_property` の書きの列と答えの写しの決定論テスト。
//!
//! 書きの列は合図を送る仕事を積んで待ち、積んだ順・panic の後・記録の行き先・外した後を見る。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の印 `set-property-answers` の表で、
//! 写しの関数の答えをその表の行（「場合」で引く）の `isError` と本文に突き合わせる。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_mcp::ToolContent;
use areka_runtime::spine::SPIN_WAIT;
use areka_sylphya::persist::{PersistFailure, PersistFailureCause, PersistScope};
use areka_sylphya::{WriteFailed, WriteOutcome};
use log_capture_kit::capture;

use super::*;
use crate::session_tests::events_named;

const DOC: &str = include_str!("../../../../doc/ssp-mcp/areka-tools.md");

const LAYERS: [Layer; 4] = [Layer::App, Layer::Ghost, Layer::Shell, Layer::Balloon];

/// 印の対の間の表の行（見出しと区切りの 2 行を除く）を欄に割る。
fn rows() -> Vec<Vec<String>> {
    let (_, rest) = DOC
        .split_once("<!-- set-property-answers:begin -->")
        .expect("始めの印");
    let (body, _) = rest
        .split_once("<!-- set-property-answers:end -->")
        .expect("終わりの印");
    body.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect()
}

/// 「場合」の欄で行を引き、`(isError, 本文)` を返す。本文の `<layer>` は層の名前に置き換える。
fn documented(case: &str, layer: Layer) -> (bool, String) {
    let rows = rows();
    let row = rows
        .iter()
        .find(|r| r[0] == case)
        .unwrap_or_else(|| panic!("表に「{case}」の行が無い"));
    let is_error = match row[1].as_str() {
        "true" => true,
        "false" => false,
        other => panic!("「{case}」の isError の欄が読めない: {other}"),
    };
    let text = row[2].trim_matches('`').replace("<layer>", layer.as_str());
    (is_error, text)
}

fn text_of(answer: &ToolOutcome) -> (bool, String) {
    match answer.content.as_slice() {
        [ToolContent::Text(text)] => (answer.is_error, text.clone()),
        other => panic!("本文 1 つの答えでない: {other:?}"),
    }
}

fn failures() -> [WriteFailed; 3] {
    [
        WriteFailed::Persist(PersistFailure {
            scope: PersistScope::Ghost,
            dir: Some(PathBuf::from(r"C:\ghost\profile\areka")),
            keys: Vec::new(),
            cause: PersistFailureCause::Io("os error 5".to_string()),
        }),
        WriteFailed::Volatile {
            key: "test.key".to_string(),
            reason: "locked".to_string(),
        },
        WriteFailed::Stopped,
    ]
}

/// 全部の結果と、それを引く表の「場合」と、MCP の側で残す記録の event（無ければ None）。
fn cases() -> Vec<(
    WriteOutcome,
    Option<Refusal>,
    &'static str,
    Option<&'static str>,
)> {
    let mut cases = vec![
        (WriteOutcome::Written, None, "書けた", None),
        (
            WriteOutcome::Refused,
            Some(Refusal::RuntimeCommand),
            "断った・運行の命令として予約された名前",
            None,
        ),
        (
            WriteOutcome::Refused,
            Some(Refusal::FixedWriterOnly),
            "断った・areka の中の決まった書き手だけが書く名前",
            None,
        ),
        (
            WriteOutcome::Refused,
            Some(Refusal::NotSettable),
            "断った・書けない正準の語彙",
            None,
        ),
        (
            WriteOutcome::Refused,
            None,
            "断った・理由が引けない",
            Some("mcp_set_property_reason_missing"),
        ),
        (
            WriteOutcome::Withheld,
            None,
            "控えた",
            Some("mcp_set_property_withheld"),
        ),
    ];
    for failure in failures() {
        cases.push((WriteOutcome::Failed(failure), None, "書けなかった", None));
    }
    cases
}

#[test]
fn every_outcome_and_layer_answers_as_the_document_table_says() {
    for (outcome, refusal, case, _) in cases() {
        for layer in LAYERS {
            let answer = answer(outcome.clone(), layer, refusal, "Emily", "test.key");
            assert_eq!(
                text_of(&answer),
                documented(case, layer),
                "（{case}・{} の層）",
                layer.as_str()
            );
        }
    }
}

#[test]
fn records_only_the_withheld_warn_and_the_missing_reason_error() {
    for (outcome, refusal, case, event) in cases() {
        for layer in LAYERS {
            let (_, events) =
                capture(|| answer(outcome.clone(), layer, refusal, "Emily", "test.key"));
            let expected: Vec<(String, Option<tracing::Level>)> = event
                .map(|name| {
                    let level = if name == "mcp_set_property_withheld" {
                        tracing::Level::WARN
                    } else {
                        tracing::Level::ERROR
                    };
                    vec![(name.to_string(), Some(level))]
                })
                .unwrap_or_default();
            let seen: Vec<(String, Option<tracing::Level>)> = events
                .iter()
                .map(|e| {
                    (
                        e.field_str("event").unwrap_or_default().to_string(),
                        Some(e.level),
                    )
                })
                .collect();
            assert_eq!(seen, expected, "（{case}・{} の層）", layer.as_str());
            if let Some(name) = event {
                let fields: Vec<_> = events_named(&events, name)
                    .into_iter()
                    .map(|e| {
                        (
                            e.field_str("ghost").map(str::to_owned),
                            e.field_str("property_name").map(str::to_owned),
                        )
                    })
                    .collect();
                assert_eq!(
                    fields,
                    vec![(Some("Emily".to_owned()), Some("test.key".to_owned()))],
                    "（{case} の記録の欄 ghost・property_name）"
                );
            }
        }
    }
}

#[test]
fn the_withheld_warn_names_the_layer_it_would_have_written() {
    for layer in LAYERS {
        let (_, events) = capture(|| answer(WriteOutcome::Withheld, layer, None, "Emily", "k"));
        let layers: Vec<_> = events_named(&events, "mcp_set_property_withheld")
            .into_iter()
            .map(|e| e.field_str("layer").map(str::to_owned))
            .collect();
        assert_eq!(layers, vec![Some(layer.as_str().to_owned())]);
    }
}

#[test]
fn reads_the_refusal_reason_from_the_key_table_only_after_a_refusal() {
    for name in ["surface.num", "areka.boot.count", "test.free_key"] {
        let ByName::Refused(reason) = rule_of(KEY_TABLE, name).by_name else {
            assert_eq!(refusal_of(name), None, "（{name}）");
            assert_eq!(
                answer_reading_the_table(WriteOutcome::Written, Layer::Ghost, "Emily", name),
                answer(WriteOutcome::Written, Layer::Ghost, None, "Emily", name),
                "（{name}）"
            );
            continue;
        };
        assert_eq!(refusal_of(name), Some(reason), "（{name}）");
        assert_eq!(
            answer_reading_the_table(WriteOutcome::Refused, Layer::Ghost, "Emily", name),
            answer(
                WriteOutcome::Refused,
                Layer::Ghost,
                Some(reason),
                "Emily",
                name
            ),
            "（{name}）"
        );
    }
}

fn signal(tx: &mpsc::Sender<u32>, n: u32) -> Job {
    let tx = tx.clone();
    Box::new(move || {
        let _ = tx.send(n);
    })
}

#[test]
fn the_queue_runs_jobs_in_the_pushed_order_and_keeps_going_after_a_panic() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();

    push(&mut world, signal(&tx, 1)).expect("積める");
    push(&mut world, Box::new(|| panic!("a write panicked"))).expect("積める");
    push(&mut world, signal(&tx, 3)).expect("積める");

    let got: Vec<u32> = (0..2)
        .map(|_| rx.recv_timeout(SPIN_WAIT).expect("仕事が走る"))
        .collect();
    assert_eq!(got, [1, 3]);
}

#[test]
fn records_from_the_queue_thread_reach_the_pushers_log() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();

    let ((), events) = capture(|| {
        push(
            &mut world,
            Box::new(move || {
                tracing::warn!(event = "in_the_queue");
                let _ = tx.send(());
            }),
        )
        .expect("積める");
        rx.recv_timeout(SPIN_WAIT).expect("仕事が走る");
    });

    assert_eq!(events_named(&events, "in_the_queue").len(), 1);
}

#[test]
fn close_empties_the_slot_without_waiting_and_the_running_job_finishes() {
    let mut world = World::new();
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel();
    let done = tx.clone();
    push(
        &mut world,
        Box::new(move || {
            let _ = gate_rx.recv();
            let _ = done.send(1);
        }),
    )
    .expect("積める");

    close(&mut world);

    assert!(world.get_non_send::<WriteQueue>().is_none());
    gate_tx.send(()).expect("塞いだ仕事が待っている");
    assert_eq!(rx.recv_timeout(SPIN_WAIT), Ok(1));
}

#[test]
fn a_dead_queue_is_dropped_with_one_error_and_the_next_push_starts_a_new_one() {
    let mut world = World::new();
    let (dead, _) = mpsc::channel();
    world.insert_non_send(WriteQueue(dead));
    let (tx, rx) = mpsc::channel();

    let (pushed, events) = capture(|| push(&mut world, signal(&tx, 1)));

    assert_eq!(pushed, Err(()));
    assert_eq!(
        events_named(&events, "mcp_set_property_queue_failed").len(),
        1
    );
    assert!(world.get_non_send::<WriteQueue>().is_none());
    push(&mut world, signal(&tx, 2)).expect("起こし直して積める");
    assert_eq!(rx.recv_timeout(SPIN_WAIT), Ok(2));
}
