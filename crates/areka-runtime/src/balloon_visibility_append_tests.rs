// =============================================================================
// 判断中核 `decide` の「追記の台本」の決定論テスト
//
// 追記の台本は前のトークの待ち時間を引き継ぎ、箱の字も前の台詞の物のままなので、同じフレームに
// 着いた利用者の中断は箱にも届く。
// =============================================================================

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use areka_ghost::sink::BootCueSink;
use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand, TalkCue};

use super::test_support::*;
use super::*;
use crate::talk_clock::TalkClock;
use crate::talk_lifecycle::BalloonLifecycleSink;

const APPENDED: TalkLifecycleSignal = TalkLifecycleSignal::TalkAppended { at: SIGNAL_AT };
const BREAK: TalkLifecycleSignal = TalkLifecycleSignal::UserBreak { at: SIGNAL_AT };
const STARTED: TalkLifecycleSignal = TalkLifecycleSignal::TalkStarted {
    at: SIGNAL_AT,
    talk_id: None,
};
const FIVE_SECONDS: TalkTimeout = TalkTimeout::After(ms(5_000));

/// 出ているバルーンの上で、`end` に始まって終わる台本を 1 つ流し、立った満了予定を返す。
fn talk(
    state: &mut BalloonVisibilityState,
    end: TimePoint,
    append: bool,
    setting: Option<TalkTimeout>,
) -> Option<TimePoint> {
    let mut frame = Frame::new(&[(0, seen(3, true))]).at(end).talk_started();
    if append {
        frame = frame.signal(APPENDED);
    }
    if let Some(timeout) = setting {
        frame = frame.signal(TalkLifecycleSignal::BalloonTimeout {
            at: SIGNAL_AT,
            timeout,
        });
    }
    frame.ended_at(end).run(state);
    state.deadline
}

/// 追記が続いても、最初の台本の指定が効き続ける。数え始めはそれぞれの追記の終わり。
#[test]
fn appends_keep_the_wait_of_the_talk_before_them() {
    for (setting, wait) in [
        (Some(FIVE_SECONDS), Some(ms(5_000))),
        (Some(TalkTimeout::Never), None),
        (None, Some(TIMEOUT)),
    ] {
        let mut state = BalloonVisibilityState::default();
        talk(&mut state, at_ms(0), false, setting);
        for end in [at_ms(1_000), at_ms(2_000), at_ms(3_000)] {
            assert_eq!(
                talk(&mut state, end, true, None),
                wait.map(|wait| end + wait),
                "{setting:?} の後の追記（終わり {end}）"
            );
        }
    }
}

/// 追記の台本の指定は引き継いだ値を上書きし、その次の追記へはその値が続く。
#[test]
fn a_setting_in_the_append_replaces_the_carried_wait() {
    for (first, second, wait) in [
        (FIVE_SECONDS, TalkTimeout::After(ms(1_234)), Some(ms(1_234))),
        (FIVE_SECONDS, TalkTimeout::Never, None),
        (FIVE_SECONDS, TalkTimeout::Default, Some(TIMEOUT)),
        (TalkTimeout::Never, FIVE_SECONDS, Some(ms(5_000))),
    ] {
        let mut state = BalloonVisibilityState::default();
        talk(&mut state, at_ms(0), false, Some(first));
        for (end, setting) in [(at_ms(1_000), Some(second)), (at_ms(2_000), None)] {
            assert_eq!(
                talk(&mut state, end, true, setting),
                wait.map(|wait| end + wait),
                "{first:?} → {second:?}（終わり {end}）"
            );
        }
    }
}

/// ふつうの台本は既定へ戻す。その後の追記が引き継ぐのは既定で、もっと前の指定ではない。
#[test]
fn an_ordinary_talk_returns_to_the_default_wait() {
    for setting in [FIVE_SECONDS, TalkTimeout::Never] {
        let mut state = BalloonVisibilityState::default();
        talk(&mut state, at_ms(0), false, Some(setting));
        talk(&mut state, at_ms(1_000), true, None);
        for (end, append) in [(at_ms(2_000), false), (at_ms(3_000), true)] {
            assert_eq!(
                talk(&mut state, end, append, None),
                Some(end + TIMEOUT),
                "{setting:?} の後（終わり {end}）"
            );
        }
    }
}

/// 引き継いだ選択肢の待ちで終わる追記（選択肢の合図が無い）は、待ちが解けた時刻から、
/// 引き継いだ待ち時間で数える。
#[test]
fn a_carried_choice_wait_counts_from_the_moment_it_is_resolved() {
    let resolved = at_ms(60_000);
    let wall = Arc::new(Mutex::new(TimePoint::ZERO));
    let reader = Arc::clone(&wall);
    let clock = TalkClock::new(Arc::new(move || *reader.lock().expect("時計")));
    let (tx, rx) = channel();
    let mut sink = BalloonLifecycleSink::new(tx, clock).clone_box();
    sink.emit(TalkCue::scheduled(
        TimePoint::ZERO,
        TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
        TimeSpan::ZERO,
    ));
    sink.choice_wait_began();
    *wall.lock().expect("時計") = resolved;
    drop(sink);

    let mut state = BalloonVisibilityState::default();
    talk(&mut state, at_ms(0), false, Some(FIVE_SECONDS));
    let mut frame = Frame::new(&[(0, seen(3, true))]).at(resolved);
    for signal in rx.try_iter() {
        frame = frame.signal(signal);
    }
    let decision = frame.run(&mut state);
    assert!(decision.actions.is_empty(), "解けた瞬間に隠れない");
    assert_eq!(state.deadline, Some(resolved + ms(5_000)));
}

/// 利用者の中断と追記の始まりが同じフレームに着くと、どちらが先でも箱だけの scope も隠す対象に
/// なり、時間切れの数から外れる。間か後にふつうの台本が始まっていれば、箱の字は新しい台詞の物なので届かない。
#[test]
fn a_break_in_the_frame_of_an_append_reaches_boxes() {
    let cases: [(&str, &[TalkLifecycleSignal], bool); 7] = [
        ("中断 → 追記", &[BREAK, STARTED, APPENDED], true),
        ("始まり → 中断 → 追記", &[STARTED, BREAK, APPENDED], true),
        ("追記 → 中断", &[STARTED, APPENDED, BREAK], true),
        (
            "中断 → 追記 → 追記",
            &[BREAK, STARTED, APPENDED, STARTED, APPENDED],
            true,
        ),
        ("中断 → ふつうの台本", &[BREAK, STARTED], false),
        (
            "中断 → ふつうの台本 → 追記",
            &[BREAK, STARTED, STARTED, APPENDED],
            false,
        ),
        (
            "中断 → 追記 → ふつうの台本",
            &[BREAK, STARTED, APPENDED, STARTED],
            false,
        ),
    ];
    for (name, signals, reaches) in cases {
        let mut state = BalloonVisibilityState::default();
        let mut frame = Frame::new(&[(1, boxed(seen(0, false)))]).at(at_ms(0));
        for &signal in signals {
            frame = frame.signal(signal);
        }
        let decision = frame.ended_at(at_ms(0)).run(&mut state);
        let expected = if reaches {
            vec![hide(&[1], VisibilityTrigger::UserBreak)]
        } else {
            vec![]
        };
        assert_eq!(decision.actions, expected, "{name}");
        assert_eq!(state.deadline.is_none(), reaches, "{name}: 時間切れの数");
    }
}
