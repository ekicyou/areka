//! 終了と切り替えの控えが選択肢の待ちを解くことの決定論テスト。
//!
//! 注入した列で出た行動を全部ためて、取り消しの数と、送ってはいけないイベントの 0 件を確かめる。

use super::*;
use crate::change::{ChangeOrigin, ChangeRequest};
use crate::schedule::log_capture::{CapturedEvent, assert_logged};

const FOREVER: Option<TimeDelta> = Some(TimeDelta::ZERO);

/// 控えられる指示と、始まる手順の最初のイベント・記録の理由。
#[derive(Debug, Clone, Copy)]
enum Order {
    Close,
    CloseAll,
    Change,
    /// 台本に書いた切り替え。
    ScriptedChange,
}

const ORDERS: [Order; 4] = [
    Order::Close,
    Order::CloseAll,
    Order::Change,
    Order::ScriptedChange,
];

impl Order {
    fn input(self) -> Input {
        match self {
            Order::Close => Input::CloseRequest {
                reason: CloseReason::User { scope: 0 },
            },
            Order::CloseAll => Input::CloseRequest {
                reason: CloseReason::UserAll { scope: 0 },
            },
            Order::Change => Input::ChangeGhost(change_request()),
            Order::ScriptedChange => Input::ChangeGhost(ChangeRequest {
                origin: ChangeOrigin::Automatic,
                ..change_request()
            }),
        }
    }

    fn first_event(self) -> &'static str {
        match self {
            Order::Close => "OnClose",
            Order::CloseAll => "OnCloseAll",
            Order::Change | Order::ScriptedChange => "OnGhostChanging",
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Order::Close | Order::CloseAll => "close_pending",
            Order::Change | Order::ScriptedChange => "change_pending",
        }
    }
}

/// 進めた結果と、そのときの記録。
fn feed(state: State, input: Input) -> (State, Vec<Action>, Vec<CapturedEvent>) {
    let mut out = None;
    let events = capture(|| out = Some(go(state, input)));
    let (state, actions) = out.expect("進めた結果");
    (state, actions, events)
}

/// 取り消し 1 つだけが出て帳簿が消え、理由つきの記録が 1 行残ったことを確かめる。
fn assert_released(state: &State, actions: &[Action], events: &[CapturedEvent], why: (u64, &str)) {
    let (talk_id, reason) = why;
    assert!(
        matches!(actions, [Action::CancelChoice { talk_id: id }] if id.0 == talk_id),
        "取り消し 1 つだけを出す（起こす頼みも出さない）"
    );
    assert!(state.choice.is_none(), "帳簿は先に消える");
    assert!(
        state.user_break_talk.is_none(),
        "利用者の中断として扱わない（`OnBalloonBreak` も `\\-` の予約による終了も起こさない）"
    );
    let line = logged_once(events, Level::INFO, "choice_wait_released");
    assert_eq!(line.fields["reason"], reason);
    assert_eq!(line.fields["talk_id"], talk_id.to_string());
}

/// 解けたトークの完了で手順が始まり、その一括がイベント 1 つだけであることを確かめる。
fn assert_procedure_starts(state: State, talk_id: u64, order: Order) {
    let (_, actions) = go(state, done(talk_id, TalkEndReason::Interrupted));
    assert_eq!(only_get(&actions).0, order.first_event(), "{order:?}");
}

/// 待たれている間の指示は、期限の有無に関わらず、取り消し 1 つに続いてすぐに手順を始める。
#[test]
fn an_order_during_the_wait_releases_it_and_starts_the_procedure() {
    for directive in [None, Some(delta_ms(5_000)), FOREVER] {
        for order in ORDERS {
            let (state, actions, events) = feed(waiting(directive), order.input());
            assert_released(&state, &actions, &events, (3, order.reason()));
            assert_procedure_starts(state, 3, order);
        }
    }
}

/// 再生中の指示はトークを止めず、区切りに着いた知らせで、起こす頼みの代わりに取り消しを出す。
#[test]
fn an_order_during_the_playback_releases_the_wait_when_it_is_reached() {
    for directive in [None, FOREVER] {
        for order in ORDERS {
            let (state, actions, events) = feed(steady(active(3, "OnMenu")), order.input());
            assert!(actions.is_empty(), "{order:?}: 字は最後まで流す");
            assert_not_logged(&events, "choice_wait_released");
            let (state, actions, events) =
                feed(state, choice_waiting(3, &[CHOICE_ID], 1_000, directive));
            assert_released(&state, &actions, &events, (3, order.reason()));
            assert_procedure_starts(state, 3, order);
        }
    }
}

/// 引き継いだ待ちは、追記の字が続いている間は解かず、区切りに着いた知らせで解く。
#[test]
fn an_order_while_the_append_plays_waits_for_its_end() {
    for order in ORDERS {
        let (state, actions, events) = feed(append_to(waiting(None), APPEND), order.input());
        assert!(actions.is_empty(), "{order:?}: 追記の字は最後まで流す");
        assert_not_logged(&events, "choice_wait_released");
        assert_carried(&state, 10, &[CHOICE_ID], None);
        let (state, actions, events) = feed(state, choice_waiting(10, &[CHOICE_ID], 2_000, None));
        assert_released(&state, &actions, &events, (10, order.reason()));
        assert_procedure_starts(state, 10, order);
    }
}

/// 指示が重なっても取り消しは 1 つだけで、切り替えの後の終了は終了が勝つ。
#[test]
fn a_second_order_does_not_cancel_twice() {
    for (first, second, starts) in [
        (Order::Close, Order::Close, "OnClose"),
        (Order::Change, Order::Close, "OnClose"),
        (Order::Close, Order::Change, "OnClose"),
        (Order::Change, Order::Change, "OnGhostChanging"),
    ] {
        let (state, actions, events) = feed(waiting(None), first.input());
        assert_released(&state, &actions, &events, (3, first.reason()));
        let (state, actions, events) = feed(state, second.input());
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::CancelChoice { .. })),
            "{first:?} → {second:?}"
        );
        assert_not_logged(&events, "choice_wait_released");
        let (_, actions) = go(state, done(3, TalkEndReason::Interrupted));
        let get = actions.last().expect("手順の最初のイベント");
        assert_eq!(expect_get_call(get).0, starts, "{first:?} → {second:?}");
    }
}

/// 解いた後に行き違いで届いた選択・期限の知らせ・期限を過ぎた刻みは、何のイベントも送らない。
#[test]
fn late_picks_and_deadline_notices_after_the_release_send_nothing() {
    for order in ORDERS {
        let (state, _) = go(waiting(Some(delta_ms(500))), order.input());
        let (state, actions, events) = feed(state, choose(CHOICE_ID));
        assert!(actions.is_empty(), "{order:?}");
        assert_logged(&events, Level::WARN, "choice_rejected_no_wait");
        let (state, actions, events) = feed(state, Input::ChoiceTimeoutDue { now: at_ms(1_500) });
        assert!(actions.is_empty(), "{order:?}");
        assert_logged(&events, Level::TRACE, "choice_timeout_due_not_fired");
        let (state, actions) = go(state, Input::Tick { now: at_ms(9_000) });
        assert!(
            matches!(
                actions.as_slice(),
                [Action::ShioriRequest(ShioriCall::Notify { id, .. })]
                    if id.as_str() == "OnSecondChange"
            ),
            "{order:?}: 解けるまでの刻みはふつうの知らせだけ"
        );
        assert_procedure_starts(state, 3, order);
    }
}

/// 選択か時間切れの返事を待っている段では解かず、返事の後のトークの終わりで手順が始まる。
#[test]
fn an_order_during_a_pending_reply_leaves_the_ledger_to_the_reply() {
    for order in ORDERS {
        let (cascading, _) = go(waiting(None), choose(CHOICE_ID));
        let (timing_out, _) = go(
            waiting(Some(delta_ms(500))),
            Input::ChoiceTimeoutDue { now: at_ms(1_500) },
        );
        for (state, resolved) in [(cascading, true), (timing_out, false)] {
            let (state, actions, events) = feed(state, order.input());
            assert!(actions.is_empty(), "{order:?}");
            assert_not_logged(&events, "choice_wait_released");
            assert!(state.choice.is_some(), "{order:?}: 段の帳簿は残る");
            let (state, actions) = go(state, no_content());
            let (state, _, actions) = decline_all(state, actions);
            match actions.as_slice() {
                [Action::ResolveChoice { .. }] => assert!(resolved),
                [Action::CancelChoice { .. }] => assert!(!resolved),
                _ => panic!("{order:?}: 解決か取り消しが 1 つだけ出る"),
            }
            assert_procedure_starts(state, 3, order);
        }
    }
}

/// 返事の台本に選択肢があっても、控えた指示は次のトークの区切りで待ちを解く。
#[test]
fn an_order_survives_a_script_that_answers_the_pick() {
    for order in ORDERS {
        let (state, _) = go(waiting(None), choose(CHOICE_ID));
        let (state, _) = go(state, order.input());
        let (state, actions) = go(
            state,
            Input::ShioriReply {
                outcome: value(PLAIN),
                origin: "OnChoiceSelectEx",
            },
        );
        assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
        let (state, actions) = translate(state, PLAIN);
        assert!(
            matches!(
                actions.as_slice(),
                [Action::ResolveChoice { .. }, Action::StartTalk(_)]
            ),
            "{order:?}"
        );
        let (state, actions, events) =
            feed(state, choice_waiting(10, &[CHOICE_ID], 2_000, FOREVER));
        assert_released(&state, &actions, &events, (10, order.reason()));
        assert_procedure_starts(state, 10, order);
    }
}

/// 選択の受理と行き違った区切りの知らせが帳簿を作り直しても、指示の前後どちらでも手順は止まらない。
#[test]
fn a_wait_notice_crossing_the_pick_does_not_hold_the_procedure() {
    for order in ORDERS {
        for order_first in [true, false] {
            let picked = || {
                let (state, actions) = go(append_to(waiting(None), APPEND), choose(CHOICE_ID));
                decline_all(state, actions).0
            };
            let notice = choice_waiting(10, &[CHOICE_ID], 2_000, FOREVER);
            let (first, second) = if order_first {
                (order.input(), notice)
            } else {
                (notice, order.input())
            };
            let (state, _) = go(picked(), first);
            let (state, actions, events) = feed(state, second);
            assert_released(&state, &actions, &events, (10, order.reason()));
            let (_, actions) = go(state, done(10, TalkEndReason::Ended));
            assert_eq!(only_get(&actions).0, order.first_event(), "{order:?}");
        }
    }
}

fn no_content() -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::NoContent,
        origin: "OnChoiceSelectEx",
    }
}
