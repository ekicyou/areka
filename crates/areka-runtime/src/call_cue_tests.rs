//! `CallCueSink` の自己選別と送り出しの決定論テスト。
//!
//! 確かめること: `\![call,ghost,名]` が名前を無変形で要求 1 件（`raise_event` 偽）にすること・
//! `--option=raise-event` で真になること・`call` の他の選別子／裸の `call`／`change`／他の名前が 0 件で
//! 警告も出さないこと・名前なしが `warn!` 1 件で 0 件・知らない option が `warn!` 1 件で要求は出す
//! こと・受信端が落ちていても落ちずに記録すること。

use super::*;
use crate::consumer_ledger::test_support::{broken_custom_cue, carrier_cue};
use crate::source_text_test_support::{code_only, index_of};
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use log_capture_kit::{CapturedEvent, capture};
use std::sync::mpsc::{Receiver, channel};

// ---------------------------------------------------------------- 道具立て

fn sink() -> (CallCueSink, Receiver<CallRequestRaw>) {
    let (tx, rx) = channel();
    (CallCueSink::new(tx), rx)
}

/// 1 つの cue を流し、送られた要求と記録を返す。
fn emit_one(name: &str, tokens: &[&str]) -> (Vec<CallRequestRaw>, Vec<CapturedEvent>) {
    let (mut sink, rx) = sink();
    let ((), events) = capture(|| sink.emit(carrier_cue(name, tokens)));
    (rx.try_iter().collect(), events)
}

fn warns(events: &[CapturedEvent]) -> Vec<Option<&str>> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| e.field_str("event"))
        .collect()
}

fn raw(name: &str, raise_event: bool) -> CallRequestRaw {
    CallRequestRaw {
        name: name.to_owned(),
        raise_event,
    }
}

// ---------------------------------------------------------------- 受理

/// `\![call,ghost,名]` は名前を無変形で運ぶ要求 1 件（`OnGhostCalling` は送らない）。
#[test]
fn call_ghost_with_name_sends_one_request_without_raise_event() {
    let (sent, events) = emit_one("call", &["ghost", "Emily/Phase 4.5"]);
    assert_eq!(sent, vec![raw("Emily/Phase 4.5", false)], "名前は無変形");
    assert_eq!(warns(&events), Vec::<Option<&str>>::new(), "警告なし");
}

/// `--option=raise-event` 付きは `raise_event` 真。
#[test]
fn raise_event_option_sets_raise_event() {
    let (sent, events) = emit_one("call", &["ghost", "B", "--option=raise-event"]);
    assert_eq!(sent, vec![raw("B", true)]);
    assert_eq!(warns(&events), Vec::<Option<&str>>::new(), "警告なし");
}

/// 知らない option は `warn!` 1 件で無視し、要求は出す。
#[test]
fn unknown_option_warns_and_still_sends() {
    let (sent, events) = emit_one("call", &["ghost", "B", "--option=unknown"]);
    assert_eq!(
        sent,
        vec![raw("B", false)],
        "知らない option は切替を止めない"
    );
    assert_eq!(warns(&events), vec![Some("call_cue_unknown_option")]);
}

/// option が複数並んでも、知らないものだけ警告し、`raise-event` は位置によらず効く。
#[test]
fn mixed_options_warn_only_the_unknown_one() {
    let (sent, events) = emit_one(
        "call",
        &["ghost", "B", "--option=unknown", "--option=raise-event"],
    );
    assert_eq!(sent, vec![raw("B", true)]);
    assert_eq!(warns(&events), vec![Some("call_cue_unknown_option")]);
}

// ---------------------------------------------------------------- 名前なし

/// 名前の無い `\![call,ghost]`（空の名前も）は `warn!` 1 件で 0 件。
#[test]
fn missing_name_warns_and_sends_nothing() {
    for tokens in [&["ghost"][..], &["ghost", ""][..]] {
        let (sent, events) = emit_one("call", tokens);
        assert!(sent.is_empty(), "{tokens:?}: 名前なしは送らない");
        assert_eq!(
            warns(&events),
            vec![Some("call_ghost_no_name")],
            "{tokens:?}: 名前なしは警告 1 件"
        );
    }
}

// ---------------------------------------------------------------- 担当外

/// `call` の他の選別子・裸の `call`・他の名前（`change` を含む）は 0 件で警告も出さない。
#[test]
fn not_ours_is_benign_skip_without_warning() {
    let cases: [(&str, &[&str]); 5] = [
        ("call", &["shell", "S"]),
        ("call", &["balloon", "X", "--option=raise-event"]),
        ("call", &[]),
        ("change", &["ghost", "B"]),
        ("open", &["ghost", "B"]),
    ];
    for (name, tokens) in cases {
        let (sent, events) = emit_one(name, tokens);
        assert!(sent.is_empty(), "{name} {tokens:?}: 担当外は送らない");
        assert!(warns(&events).is_empty(), "{name} {tokens:?}: 警告しない");
    }
}

/// キャリアでない cue は送らない。
#[test]
fn non_carrier_cue_is_benign_skip() {
    let (mut sink, rx) = sink();
    sink.emit(TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::Text("アヒル".into()),
        dola::TimeSpan::ZERO,
    ));
    assert_eq!(rx.try_iter().count(), 0);
}

/// 開封できない自分宛（`call`）の荷物は警告を残し、送らない。
#[test]
fn unopenable_call_warns_and_sends_nothing() {
    let (mut sink, rx) = sink();
    let ((), events) = capture(|| sink.emit(broken_custom_cue("0", "call")));
    assert_eq!(rx.try_iter().count(), 0);
    assert_eq!(warns(&events), vec![Some("call_cue_unopenable")]);
}

// ---------------------------------------------------------------- 送出の失敗

/// 受信端が落ちていても落ちず、送れなかったことを記録する。
#[test]
fn dropped_receiver_is_logged_and_does_not_panic() {
    let (mut sink, rx) = sink();
    drop(rx);
    let ((), events) = capture(|| sink.emit(carrier_cue("call", &["ghost", "B"])));
    assert_eq!(warns(&events), vec![Some("call_cue_send_failed")]);
}

// ---------------------------------------------------------------- 刻みを起こす

/// 刻みを起こす呼出はちょうど 1 つで、自己選別の後・送れたときだけ（送出の失敗の記録より後ろの枝）。
/// 起こすかどうかは送られた要求にも記録にも映らないので、ソースの前後関係で押さえる。
#[test]
fn the_call_wake_is_marked_once_after_a_successful_send() {
    let code = code_only(include_str!("call_cue.rs"));
    assert_eq!(
        code.matches("TickWaker::new().wake()").count(),
        1,
        "起こす呼出はちょうど 1 つ"
    );
    let mark_at = index_of(&code, "TickWaker::new().wake()");
    let skip_at = index_of(&code, "担当外のコマンドを読み飛ばす（自己選別）");
    let send_at = index_of(&code, "self.tx.send(");
    let failed_at = index_of(&code, "call_cue_send_failed");
    assert!(
        skip_at < mark_at,
        "自己選別より後ろ（選別={skip_at}・旗={mark_at}）"
    );
    assert!(
        send_at < mark_at,
        "送り出しの後（送出={send_at}・旗={mark_at}）"
    );
    assert!(
        failed_at < mark_at && code[failed_at..mark_at].contains("} else {"),
        "送出の失敗の枝ではなく成功の枝（失敗の記録={failed_at}・旗={mark_at}）"
    );
}
