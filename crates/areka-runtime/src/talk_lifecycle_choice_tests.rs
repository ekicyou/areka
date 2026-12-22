// =============================================================================
// BalloonLifecycleSink の「選択肢を出した」の合図の檻
//
//   ⑴ 選択肢の合図 2 つでも `ChoiceShown` は 1 回・`TalkStarted` の後で `TalkEnded` の前
//   ⑵ 選択肢の無いトーク・アンカーだけのトークでは送らない
//   ⑶ 複製ごとに「送った」の印が戻る（次のトークでもまた 1 回送る）
//   ⑷ スコープを問わない（別の話し手の選択肢でも同じ 1 回）
// =============================================================================

use super::*;
use crate::frame::test_support::zero_clock;
use areka_ghost::sink::BootCueSink;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use std::sync::mpsc::{Receiver, channel};

fn cue(actor: &str, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(actor),
        command,
        dola::TimeSpan::ZERO,
    )
}

fn choice(actor: &str, id: &str) -> TalkCue {
    cue(
        actor,
        CueCommand::Choice {
            id: id.into(),
            text: id.into(),
            references: vec![],
        },
    )
}

fn text(actor: &str) -> TalkCue {
    cue(actor, CueCommand::Text("あ".into()))
}

/// 登録の原本を作る（終わりの時刻はこの檻の関心外なので、時計は止めたままでよい）。
fn registered() -> (BalloonLifecycleSink, Receiver<TalkLifecycleSignal>) {
    let (tx, rx) = channel();
    (BalloonLifecycleSink::new(tx, zero_clock()), rx)
}

/// 1 トークぶんの受け口へ cue を流して落とし、届いた合図の列を返す。
fn run_talk(
    registered: &BalloonLifecycleSink,
    rx: &Receiver<TalkLifecycleSignal>,
    cues: Vec<TalkCue>,
) -> Vec<TalkLifecycleSignal> {
    let mut sink: Box<dyn BootCueSink> = registered.clone_box();
    for c in cues {
        sink.emit(c);
    }
    drop(sink);
    rx.try_iter().collect()
}

fn count_choice_shown(signals: &[TalkLifecycleSignal]) -> usize {
    signals
        .iter()
        .filter(|s| matches!(s, TalkLifecycleSignal::ChoiceShown { .. }))
        .count()
}

fn position(signals: &[TalkLifecycleSignal], pred: impl Fn(&TalkLifecycleSignal) -> bool) -> usize {
    signals
        .iter()
        .position(pred)
        .unwrap_or_else(|| panic!("合図が見つからない: {signals:?}"))
}

/// ⑴ 選択肢の合図 2 つで 1 回だけ、開始の後で終わりの前に送る。
#[test]
fn two_choices_send_choice_shown_once_between_start_and_end() {
    let (registered, rx) = registered();
    let signals = run_talk(
        &registered,
        &rx,
        vec![text("0"), choice("0", "OnA"), choice("0", "OnB")],
    );

    assert_eq!(count_choice_shown(&signals), 1, "{signals:?}");
    let started = position(&signals, |s| {
        matches!(s, TalkLifecycleSignal::TalkStarted { .. })
    });
    let shown = position(&signals, |s| {
        matches!(s, TalkLifecycleSignal::ChoiceShown { .. })
    });
    let ended = position(&signals, |s| {
        matches!(s, TalkLifecycleSignal::TalkEnded { .. })
    });
    assert!(started < shown && shown < ended, "{signals:?}");
}

/// ⑴ 選択肢が台本の先頭の cue でも、開始の合図が先に出る。
#[test]
fn choice_as_first_cue_still_follows_talk_started() {
    let (registered, rx) = registered();
    let signals = run_talk(&registered, &rx, vec![choice("0", "OnA")]);
    assert!(
        matches!(signals[0], TalkLifecycleSignal::TalkStarted { .. }),
        "{signals:?}"
    );
    assert_eq!(count_choice_shown(&signals), 1, "{signals:?}");
}

/// ⑵ 選択肢の無いトークでは送らない。
#[test]
fn talk_without_choices_sends_no_choice_shown() {
    let (registered, rx) = registered();
    let signals = run_talk(&registered, &rx, vec![text("0"), text("1")]);
    assert_eq!(count_choice_shown(&signals), 0, "{signals:?}");
}

/// ⑵ アンカーだけのトークでは送らない（アンカーは選択肢に数えない）。
#[test]
fn anchor_only_talk_sends_no_choice_shown() {
    let (registered, rx) = registered();
    let signals = run_talk(
        &registered,
        &rx,
        vec![
            cue(
                "0",
                CueCommand::AnchorBegin {
                    id: "OnJump".into(),
                    references: vec![],
                },
            ),
            text("0"),
            cue("0", CueCommand::AnchorEnd),
        ],
    );
    assert_eq!(count_choice_shown(&signals), 0, "{signals:?}");
}

/// ⑶ 複製ごとに印が戻る——選択肢つきのトークの次のトークでもまた 1 回、選択肢の無い
/// トークでは 0 回。
#[test]
fn each_clone_resets_the_sent_mark() {
    let (registered, rx) = registered();
    let first = run_talk(&registered, &rx, vec![choice("0", "OnA")]);
    let second = run_talk(&registered, &rx, vec![choice("0", "OnB")]);
    let third = run_talk(&registered, &rx, vec![text("0")]);
    assert_eq!(
        (
            count_choice_shown(&first),
            count_choice_shown(&second),
            count_choice_shown(&third)
        ),
        (1, 1, 0)
    );
}

/// ⑷ スコープを問わない——別の話し手の選択肢が混ざっても 1 回。
#[test]
fn choices_in_any_scope_count_once() {
    let (registered, rx) = registered();
    let signals = run_talk(
        &registered,
        &rx,
        vec![text("1"), choice("1", "OnA"), choice("0", "OnB")],
    );
    assert_eq!(count_choice_shown(&signals), 1, "{signals:?}");
}

/// 追記の合図の cue。
fn append_cue() -> TalkCue {
    cue(
        "0",
        CueCommand::command_carrier(areka_sakura::contract::APPEND_TAG_CARRIER, Vec::new()),
    )
}

/// 追記の合図で始まるトークの始まりは、`TalkStarted` と 2 つに分けず `TalkAppended` 1 つで送る。
#[test]
fn an_append_talk_starts_with_talk_appended_alone() {
    let (registered, rx) = registered();
    let talk_id = TalkId(7);
    let mut sink = registered.clone_box();
    sink.begin_talk(
        talk_id,
        areka_sakura::contract::ScriptOrigin::GHOST,
        &Default::default(),
    );
    sink.emit(append_cue());
    sink.emit(text("0"));
    drop(sink);
    let signals: Vec<_> = rx.try_iter().collect();
    assert!(
        matches!(
            signals[..],
            [
                TalkLifecycleSignal::TalkAppended {
                    at: dola::TimePoint::ZERO,
                    talk_id: Some(TalkId(7)),
                },
                TalkLifecycleSignal::DisplayEndAt { .. },
                TalkLifecycleSignal::TalkEnded { .. },
            ]
        ),
        "{signals:?}"
    );
}

/// 追記の合図の無いトークでは送らない。
#[test]
fn talk_without_append_cue_sends_no_talk_appended() {
    let (registered, rx) = registered();
    let signals = run_talk(&registered, &rx, vec![text("0")]);
    assert!(
        !signals
            .iter()
            .any(|s| matches!(s, TalkLifecycleSignal::TalkAppended { .. })),
        "{signals:?}"
    );
}

/// 時計が 4,200 ms を指す受け口で 1 トークを回す。`before` を流し、待ちの始まりを 2 回告げ、`after` を流す。
fn run_waiting_talk(before: Vec<TalkCue>, after: Vec<TalkCue>) -> Vec<TalkLifecycleSignal> {
    let (tx, rx) = channel();
    let registered = BalloonLifecycleSink::new(
        tx,
        TalkClock::new(std::sync::Arc::new(|| {
            dola::TimePoint::ZERO + dola::TimeSpan::from_millis(4_200)
        })),
    );
    let mut sink: Box<dyn BootCueSink> = registered.clone_box();
    for c in before {
        sink.emit(c);
    }
    sink.choice_wait_began();
    sink.choice_wait_began();
    for c in after {
        sink.emit(c);
    }
    drop(sink);
    rx.try_iter().collect()
}

/// 選択肢の合図の無いトーク（引き継いだ待ち）でも、待ちの始まりで今の時刻の知らせを 1 回送る。
#[test]
fn choice_wait_began_sends_choice_shown_once_at_the_current_time() {
    let signals = run_waiting_talk(vec![append_cue()], vec![choice("0", "OnA")]);
    assert_eq!(count_choice_shown(&signals), 1, "{signals:?}");
    let now = dola::TimePoint::ZERO + dola::TimeSpan::from_millis(4_200);
    assert!(
        signals.contains(&TalkLifecycleSignal::ChoiceShown { at: now }),
        "{signals:?}"
    );
}

/// 選択肢の合図で送った後の待ちの始まりは、もう送らない。
#[test]
fn choice_wait_began_after_a_choice_cue_sends_nothing_more() {
    let signals = run_waiting_talk(vec![choice("0", "OnA")], Vec::new());
    assert_eq!(count_choice_shown(&signals), 1, "{signals:?}");
    assert!(
        signals.contains(&TalkLifecycleSignal::ChoiceShown {
            at: dola::TimePoint::ZERO
        }),
        "{signals:?}"
    );
}
