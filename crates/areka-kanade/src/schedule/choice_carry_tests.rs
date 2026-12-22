//! 帳簿の引き継ぎの決定論テスト（最上位の `schedule::step` から通す）。
//!
//! どの試験も [`go`] で進め、「再生の開始に引き継ぎがある」と「帳簿が始まるトークを指す」が
//! いつも同時に成り立つことを 1 歩ごとに確かめる。

use crate::host_post::PostOptions;
use crate::msg::{
    CloseReason, KanadeConfig, MouseButton, MouseEventKind, MouseInput, ShioriCall, ShioriDownKind,
    ShioriFailure, ShioriOutcome,
};
use crate::schedule::balloon_events::BreakNote;
use crate::schedule::log_capture::{assert_no_error_logs, assert_not_logged, capture, logged_once};
use crate::schedule::sstp::{NOTIFY_ORIGIN, SstpAsk};
use crate::schedule::steady::test_support::{choice_input_of, expect_get_call, status_wire};
use crate::schedule::translate::Translated;
use crate::schedule::translate_test_support::{
    CHOICE_ID, active, assert_no_choice_events_follow, change_request, config, only_get, steady,
    strip_answer,
};
use crate::schedule::{Action, ChoicePhase, Input, Phase, State, current_talk_id, step};
use crate::talk::{StartTalk, TalkDone, TalkEndReason, TalkId};
use areka_talk::{AppendHead, ChoiceCarry, SecurityLevel};
use dola::TimeDelta;
use dola::time::testing::{at_ms, delta_ms};
use tracing::Level;

const PLAIN: &str = r"ふつうの台本\e";
const APPEND: &str = r"\C追記\e";
const APPEND_CHOICE: &str = r"\C\q[追記の選択肢,追記1]\e";
const APPEND_FOREVER: &str = r"\C\*追記\e";
const APPEND_DEFAULT: &str = r"\C\![set,choicetimeout]追記\e";
const APPEND_QUIT: &str = r"\Cさようなら\-";

/// 試験用の頭の読み（決まった台本だけに答える）。
fn read_append(script: &str) -> Option<AppendHead> {
    let head = |ids: &[&str], choice_timeout| AppendHead {
        choice_ids: ids.iter().map(|id| id.to_string()).collect(),
        choice_timeout,
    };
    match script {
        APPEND => Some(head(&[], None)),
        APPEND_CHOICE => Some(head(&["追記1"], None)),
        APPEND_FOREVER => Some(head(&[], Some(Some(TimeDelta::ZERO)))),
        APPEND_DEFAULT => Some(head(&[], Some(None))),
        _ => None,
    }
}

fn cfg() -> KanadeConfig {
    KanadeConfig {
        read_append,
        ..config()
    }
}

fn started(actions: &[Action]) -> Option<&StartTalk> {
    actions.iter().find_map(|action| match action {
        Action::StartTalk(start) => Some(start),
        _ => None,
    })
}

/// 1 歩進め、引き継ぎと帳簿の関係と、控えが翻訳の往復の間だけ在ることを確かめる。
fn go(state: State, input: Input) -> (State, Vec<Action>) {
    let (state, actions) = step(state, input, &cfg());
    if let Some(start) = started(&actions) {
        assert_eq!(
            start.meta.choice_carry.is_some(),
            state
                .choice
                .as_ref()
                .is_some_and(|ledger| ledger.talk_id == start.talk_id),
            "引き継ぎがあることと、帳簿が始まるトークを指すことは同時に成り立つ"
        );
    }
    if let Some(ledger) = &state.choice {
        assert_eq!(Some(ledger.talk_id), current_talk_id(&state.phase));
    }
    assert!(
        state.choice_left.is_none() || state.translate.is_some(),
        "控えは翻訳の往復の間だけ在る"
    );
    (state, actions)
}

fn done(talk_id: u64, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id: TalkId(talk_id),
        reason,
        quit_reserved: false,
    })
}

fn choice_waiting(
    talk_id: u64,
    ids: &[&str],
    display_end: i64,
    directive: Option<TimeDelta>,
) -> Input {
    Input::ChoiceWaiting {
        talk_id: TalkId(talk_id),
        choice_ids: ids.iter().map(|id| id.to_string()).collect(),
        display_end: at_ms(display_end),
        timeout_directive: directive,
    }
}

fn choose(id: &str) -> Input {
    Input::Choice(choice_input_of(id, "選んだ", &[]))
}

fn value(script: &str) -> ShioriOutcome {
    ShioriOutcome::Value(script.to_string(), SecurityLevel::Local)
}

/// トーク 3 番の選択肢が待たれている状態（表示の終わりは 1,000・次の番号は 10）。
fn waiting(directive: Option<TimeDelta>) -> State {
    go(
        steady(active(3, "OnMenu")),
        choice_waiting(3, &[CHOICE_ID], 1_000, directive),
    )
    .0
}

fn sstp_send(script: &str, ask: SstpAsk) -> Input {
    Input::SstpSend {
        script: script.to_string(),
        ask,
    }
}

fn mcp_send(script: &str) -> Input {
    sstp_send(script, SstpAsk::mcp_send(None))
}

fn post_ask(notranslate: bool) -> SstpAsk {
    SstpAsk::post(
        PostOptions {
            nobreak: false,
            notranslate,
            strict: false,
        },
        Some("印".to_string()),
        "SEND",
    )
}

/// 台本を始めさせる道。
#[derive(Debug, Clone, Copy)]
enum Route {
    EventReply,
    Post,
    McpSend,
    McpNotify,
}

const ROUTES: [Route; 4] = [
    Route::EventReply,
    Route::Post,
    Route::McpSend,
    Route::McpNotify,
];

/// 道 1 つで `script` を届け、翻訳が `translated` を返したところまで進める。
fn deliver(state: State, route: Route, script: &str, translated: &str) -> (State, Vec<Action>) {
    let (state, actions) = match route {
        Route::EventReply => {
            let (state, actions) = go(
                state,
                Input::Mouse(MouseInput {
                    scope: 0,
                    x: 1,
                    y: 2,
                    region: None,
                    kind: MouseEventKind::DoubleClick {
                        button: MouseButton::Left,
                    },
                }),
            );
            assert_eq!(only_get(&actions).0, "OnMouseDoubleClick");
            go(
                state,
                Input::ShioriReply {
                    outcome: value(script),
                    origin: "OnMouseDoubleClick",
                },
            )
        }
        Route::Post => go(state, sstp_send(script, post_ask(false))),
        Route::McpSend => go(state, mcp_send(script)),
        Route::McpNotify => {
            let (state, _) = go(
                state,
                Input::SstpNotify {
                    event: "OnTest".to_string(),
                    references: Vec::new(),
                    ask: SstpAsk::mcp_notify(None),
                },
            );
            go(
                state,
                Input::ShioriReply {
                    outcome: value(script),
                    origin: NOTIFY_ORIGIN,
                },
            )
        }
    };
    assert!(
        matches!(actions.as_slice(), [Action::Translate(_)]),
        "{route:?}: 翻訳へ預ける"
    );
    assert!(state.choice.is_none(), "預けている間、帳簿は無い");
    assert!(
        state.choice_left.is_some(),
        "預けている間は控えを残す（{route:?}）"
    );
    translate(state, translated)
}

fn translate(state: State, script: &str) -> (State, Vec<Action>) {
    go(state, Input::TranslateDone(Ok(Translated::local(script))))
}

/// 待たれている状態へ MCP で `script` を届け、再生が始まったところまで進める。
fn append_to(state: State, script: &str) -> State {
    let (state, actions) = deliver(state, Route::McpSend, script, script);
    assert!(started(&actions).is_some());
    state
}

/// 帳簿が引き継いだ形（期限なし・未到達・入力待ち）であることを確かめる。
fn assert_carried(state: &State, talk_id: u64, candidates: &[&str], directive: Option<TimeDelta>) {
    let ledger = state.choice.as_ref().expect("引き継いだ帳簿");
    assert_eq!(ledger.talk_id, TalkId(talk_id));
    assert_eq!(ledger.candidates, candidates);
    assert_eq!(ledger.deadline, None);
    assert_eq!(ledger.timeout_directive, directive);
    assert!(!ledger.reached);
    assert!(matches!(ledger.phase, ChoicePhase::Waiting));
}

/// 204 を返し続けて、選んだ後に送られるイベントの名前と最後の一括を集める。
fn decline_all(mut state: State, mut actions: Vec<Action>) -> (State, Vec<String>, Vec<Action>) {
    let mut events = Vec::new();
    while let [Action::ShioriRequest(ShioriCall::Get { .. })] = strip(&actions) {
        events.push(expect_get_call(&actions[0]).0);
        (state, actions) = go(
            state,
            Input::ShioriReply {
                outcome: ShioriOutcome::NoContent,
                origin: "OnChoiceSelectEx",
            },
        );
    }
    (state, events, actions)
}

fn strip(actions: &[Action]) -> &[Action] {
    match actions {
        [.., Action::Answered(_)] => strip_answer(actions),
        _ => actions,
    }
}

/// 届いた道に関わらず、追記の台本は待ちを引き継ぎ、引き継ぎの指令には前の台本の値が載る。
#[test]
fn an_append_script_takes_over_the_wait_on_every_route() {
    let directive = Some(delta_ms(5_000));
    for route in ROUTES {
        let mut out = None;
        let events = capture(|| {
            out = Some(deliver(
                waiting(directive),
                route,
                APPEND_CHOICE,
                APPEND_CHOICE,
            ))
        });
        let (state, actions) = out.expect("進めた結果");
        assert_carried(&state, 10, &[CHOICE_ID, "追記1"], directive);
        assert_eq!(
            started(&actions).expect("再生の開始").meta.choice_carry,
            Some(Box::new(ChoiceCarry {
                choices: Vec::new(),
                timeout_directive: directive,
            })),
            "{route:?}"
        );
        let carried = logged_once(&events, Level::INFO, "choice_wait_carried");
        let field = |name: &str| carried.fields.get(name).map(String::as_str);
        assert_eq!(field("prev_talk_id"), Some("3"));
        assert_eq!(field("talk_id"), Some("10"));
        assert_eq!(field("choice_count"), Some("2"));
        assert_not_logged(&events, "choice_ledger_cleared");
        assert_no_error_logs(&events);
    }
}

/// 翻訳に通さない台本も、開始の一括の出口で引き継ぐ。
#[test]
fn an_untranslated_append_script_takes_over_the_wait() {
    let (state, actions) = go(waiting(None), sstp_send(APPEND, post_ask(true)));
    assert_eq!(started(&actions).expect("再生の開始").script, APPEND);
    assert_carried(&state, 10, &[CHOICE_ID], None);
}

/// 引き継ぐかは翻訳の後の台本で決まる（翻訳が `\C` を付けた場合と消した場合）。
#[test]
fn the_translated_script_decides_the_carry() {
    for route in ROUTES {
        let (state, _) = deliver(waiting(None), route, PLAIN, APPEND);
        assert_carried(&state, 10, &[CHOICE_ID], None);

        let mut out = None;
        let events = capture(|| out = Some(deliver(waiting(None), route, APPEND, PLAIN)));
        let (state, actions) = out.expect("進めた結果");
        assert!(started(&actions).is_some());
        assert!(state.choice.is_none(), "{route:?}: 控えを捨てる");
        let cleared = logged_once(&events, Level::TRACE, "choice_ledger_cleared");
        assert_eq!(
            cleared.fields.get("talk_id").map(String::as_str),
            Some("3"),
            "捨てたのは前のトークの帳簿"
        );
        assert_eq!(
            cleared.fields.get("at").map(String::as_str),
            Some("not_carried")
        );
        assert_not_logged(&events, "choice_wait_carried");
    }
}

/// 追記でない台本と `\-` で終わる追記の台本は引き継がない。
#[test]
fn plain_and_quitting_scripts_drop_the_wait() {
    for script in [PLAIN, APPEND_QUIT] {
        let (state, actions) = deliver(waiting(None), Route::McpSend, script, script);
        assert!(started(&actions).is_some());
        assert_no_choice_events_follow(state, &cfg());
    }
}

/// 待ち時間の指令は、追記の台本に在ればその値、無ければ前の値。追記が続いても同じに合わせる。
#[test]
fn the_timeout_directive_is_merged_through_repeated_appends() {
    let five = Some(delta_ms(5_000));
    let state = append_to(waiting(five), APPEND_CHOICE);
    assert_carried(&state, 10, &[CHOICE_ID, "追記1"], five);

    let (state, actions) = deliver(state, Route::McpSend, APPEND_FOREVER, APPEND_FOREVER);
    assert_carried(&state, 11, &[CHOICE_ID, "追記1"], Some(TimeDelta::ZERO));
    let carry = |actions: &[Action]| {
        started(actions)
            .and_then(|start| start.meta.choice_carry.clone())
            .expect("引き継ぎ")
            .timeout_directive
    };
    assert_eq!(carry(&actions), five, "載せるのは前の台本で効いていた値");

    let (state, actions) = deliver(state, Route::McpSend, APPEND, APPEND);
    assert_carried(&state, 12, &[CHOICE_ID, "追記1"], Some(TimeDelta::ZERO));
    assert_eq!(carry(&actions), Some(TimeDelta::ZERO));

    let state = append_to(state, APPEND_DEFAULT);
    assert_carried(&state, 13, &[CHOICE_ID, "追記1"], None);
}

/// 追記の字の再生中も再生後も、`Status` は `talking,choosing`、`OnSecondChange` は Reference3 が 0 の NOTIFY。
#[test]
fn status_and_second_change_stay_choosing_while_and_after_the_append_plays() {
    let mut state = append_to(waiting(None), APPEND);
    for reached in [false, true] {
        if reached {
            state = go(state, choice_waiting(10, &[CHOICE_ID], 2_000, None)).0;
        }
        let (next, actions) = go(state, Input::Tick { now: at_ms(2_500) });
        let [action @ Action::ShioriRequest(ShioriCall::Notify { id, references, .. })] =
            actions.as_slice()
        else {
            panic!("NOTIFY 1 本のはず（着いた: {reached}）");
        };
        assert_eq!(id.as_str(), "OnSecondChange");
        assert_eq!(references[3], "0");
        assert_eq!(status_wire(action).as_deref(), Some("talking,choosing"));
        state = next;
    }
}

/// 期限は追記の終わりから数え、前のトークのために頼んであった知らせでは時間切れにならない。
#[test]
fn the_deadline_counts_from_the_end_of_the_append() {
    let five = Some(delta_ms(5_000));
    let state = append_to(waiting(five), APPEND);
    let (state, actions) = go(state, Input::ChoiceTimeoutDue { now: at_ms(6_000) });
    assert!(actions.is_empty(), "前のトークの期限の知らせ（再生中）");
    let (state, actions) = go(state, Input::Tick { now: at_ms(7_000) });
    assert!(matches!(
        actions.as_slice(),
        [Action::ShioriRequest(ShioriCall::Notify { .. })]
    ));

    let (state, actions) = go(state, choice_waiting(10, &[CHOICE_ID], 8_000, five));
    assert!(matches!(actions.as_slice(), [Action::ArmChoiceWake(at)] if *at == at_ms(13_000)));
    assert!(state.choice.as_ref().expect("帳簿").reached);
    let (state, actions) = go(state, Input::ChoiceTimeoutDue { now: at_ms(12_999) });
    assert!(actions.is_empty());
    let (state, actions) = go(state, Input::ChoiceTimeoutDue { now: at_ms(13_000) });
    let (event, references) = only_get(&actions);
    assert_eq!(event, "OnChoiceTimeout");
    assert_eq!(references, [APPEND], "Reference0 は追記の台本");

    let (_, actions) = go(
        state,
        Input::ShioriReply {
            outcome: ShioriOutcome::NoContent,
            origin: "OnChoiceTimeout",
        },
    );
    assert!(matches!(
        actions.as_slice(),
        [Action::CancelChoice {
            talk_id: TalkId(10)
        }]
    ));
}

/// `\*` の追記の後の待ちは期限を持たない。
#[test]
fn an_append_without_timeout_never_expires() {
    let state = append_to(waiting(Some(delta_ms(5_000))), APPEND_FOREVER);
    let (state, actions) = go(
        state,
        choice_waiting(10, &[CHOICE_ID], 2_000, Some(TimeDelta::ZERO)),
    );
    assert!(actions.is_empty(), "起こす頼みを出さない");
    let (_, actions) = go(
        state,
        Input::Tick {
            now: at_ms(9_000_000),
        },
    );
    assert!(matches!(
        actions.as_slice(),
        [Action::ShioriRequest(ShioriCall::Notify { .. })]
    ));
}

/// 追記の字の途中でも後でも、前の選択肢も追記の選択肢も、ふつうの選択肢と同じイベントになる。
#[test]
fn picking_a_carried_choice_sends_the_usual_events() {
    for id in [CHOICE_ID, "追記1"] {
        for reached in [false, true] {
            let mut state = append_to(waiting(None), APPEND_CHOICE);
            if reached {
                state = go(
                    state,
                    choice_waiting(10, &[CHOICE_ID, "追記1"], 2_000, None),
                )
                .0;
            }
            let (state, actions) = go(state, choose(id));
            let (state, events, actions) = decline_all(state, actions);
            assert_eq!(events, ["OnChoiceSelectEx", "OnChoiceSelect"]);
            assert!(matches!(
                actions.as_slice(),
                [Action::ResolveChoice { talk_id: TalkId(10), id: resolved }] if resolved == id
            ));
            assert!(state.choice.is_none(), "選択で待ちは終わる");
            let (state, _) = go(state, done(10, TalkEndReason::Ended));
            assert!(matches!(state.phase, Phase::Steady { talk: None }));
        }
    }
}

/// 選択の受理と区切りの知らせが行き違っても、続くトークの終わりで帳簿が消える。
#[test]
fn a_wait_notice_crossing_the_pick_leaves_no_ledger() {
    let (state, actions) = go(append_to(waiting(None), APPEND), choose(CHOICE_ID));
    let (state, _, _) = decline_all(state, actions);
    let (state, _) = go(state, choice_waiting(10, &[CHOICE_ID], 2_000, None));
    let mut out = None;
    let events = capture(|| out = Some(go(state, done(10, TalkEndReason::Ended))));
    let (state, _) = out.expect("進めた結果");
    assert_no_error_logs(&events);
    assert!(matches!(state.phase, Phase::Steady { talk: None }));
    assert_no_choice_events_follow(state, &cfg());
}

/// 追記の字の途中で選び、ゴーストが台本を返したら、その台本が追記でも待ちは引き継がない。
#[test]
fn a_script_answering_the_pick_does_not_take_over_the_wait() {
    let (state, _) = go(append_to(waiting(None), APPEND), choose(CHOICE_ID));
    let (state, actions) = go(
        state,
        Input::ShioriReply {
            outcome: value(APPEND),
            origin: "OnChoiceSelectEx",
        },
    );
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    let (state, actions) = translate(state, APPEND);
    assert!(matches!(
        actions.as_slice(),
        [
            Action::ResolveChoice {
                talk_id: TalkId(10),
                ..
            },
            Action::StartTalk(_)
        ]
    ));
    assert!(state.choice.is_none());
}

/// 待ちが終わった後（選んだ・時間切れ・中断）と、待ちが始まる前の追記は、選択肢を選べるようにしない。
#[test]
fn an_append_outside_a_wait_has_nothing_to_take_over() {
    let picked = {
        let (state, actions) = go(waiting(None), choose(CHOICE_ID));
        decline_all(state, actions).0
    };
    let timed_out = {
        let (state, _) = go(
            waiting(Some(delta_ms(1_000))),
            Input::ChoiceTimeoutDue { now: at_ms(2_000) },
        );
        go(
            state,
            Input::ShioriReply {
                outcome: ShioriOutcome::NoContent,
                origin: "OnChoiceTimeout",
            },
        )
        .0
    };
    let broken = go(
        waiting(None),
        Input::UserBreak {
            scope: 0,
            talk_id: Some(TalkId(3)),
        },
    )
    .0;
    let not_yet = steady(active(3, "OnMenu"));
    for (label, state) in [
        ("選んだ", picked),
        ("時間切れ", timed_out),
        ("中断", broken),
        ("表示の途中", not_yet),
    ] {
        let (state, _) = go(state, mcp_send(APPEND));
        let (state, actions) = translate(state, APPEND);
        assert_eq!(
            started(&actions).expect("再生の開始").meta.choice_carry,
            None,
            "{label}"
        );
        assert!(state.choice.is_none(), "{label}");
    }
}

/// 時間切れの返事の台本は、追記でも待ちを引き継がない。
#[test]
fn a_script_answering_the_timeout_does_not_take_over_the_wait() {
    let (state, _) = go(
        waiting(Some(delta_ms(1_000))),
        Input::ChoiceTimeoutDue { now: at_ms(2_000) },
    );
    let (state, _) = go(
        state,
        Input::ShioriReply {
            outcome: value(APPEND),
            origin: "OnChoiceTimeout",
        },
    );
    let (state, actions) = translate(state, APPEND);
    assert!(started(&actions).is_some());
    assert!(state.choice.is_none());
}

/// 引き継いだ待ちは、トークの終わり（消えた選択肢・始まらなかった相手）と中断で消える。
#[test]
fn a_carried_wait_ends_with_its_talk_or_a_user_break() {
    for reason in [TalkEndReason::Ended, TalkEndReason::Interrupted] {
        let (state, _) = go(append_to(waiting(None), APPEND), done(10, reason));
        assert_no_choice_events_follow(state, &cfg());
    }

    let (state, actions) = go(
        append_to(waiting(None), APPEND),
        Input::UserBreak {
            scope: 0,
            talk_id: Some(TalkId(10)),
        },
    );
    assert!(matches!(
        actions.as_slice(),
        [Action::CancelChoice {
            talk_id: TalkId(10)
        }]
    ));
    assert_no_choice_events_follow(state, &cfg());
}

fn user_break(talk_id: u64) -> Input {
    Input::UserBreak {
        scope: 1,
        talk_id: Some(TalkId(talk_id)),
    }
}

/// 前のトークの番号を指す中断が、今のトーク `current` を止めることを確かめる。
fn assert_break_stops_current(state: State, pressed: u64, current: u64) {
    let (state, actions) = go(state, user_break(pressed));
    assert!(
        matches!(actions.as_slice(), [Action::CancelChoice { talk_id }] if *talk_id == TalkId(current)),
        "{pressed} 番を指す中断は、今のトーク {current} 番だけを止める"
    );
    assert_eq!(
        state.user_break_talk,
        Some(BreakNote {
            talk_id: TalkId(current),
            scope: 1
        })
    );
    let (state, actions) = go(state, done(current, TalkEndReason::Interrupted));
    assert_eq!(only_get(&actions).0, "OnBalloonBreak");
    assert_no_choice_events_follow(state, &cfg());
}

/// `pressed` 番を指す中断が何も止めず、待ちの有無も変えないことを確かめる。
fn assert_break_is_other_talk(state: State, pressed: u64) {
    let waiting = state.choice.is_some();
    let mut out = None;
    let events = capture(|| out = Some(go(state, user_break(pressed))));
    let (state, actions) = out.expect("進めた結果");
    assert!(actions.is_empty(), "{pressed} 番では止めない");
    assert_eq!(state.user_break_talk, None);
    assert_eq!(state.choice.is_some(), waiting);
    let refused = logged_once(&events, Level::DEBUG, "balloon_break_no_talk");
    assert_eq!(
        refused.fields.get("reason").map(String::as_str),
        Some("other_talk")
    );
    logged_once(&events, Level::INFO, "balloon_event_not_sent");
}

/// 追記の台本が画面で始まる前は、押したバルーンが前のトークの番号を指す。その中断も今のトークを止める。
/// 追記がすぐ区切りに着いて帳簿を作り直しても、画面が前の番号を返すことがあるので同じに扱う。
#[test]
fn a_break_naming_a_talk_of_the_carried_wait_stops_the_current_talk() {
    let reach = |state, talk_id| go(state, choice_waiting(talk_id, &[CHOICE_ID], 2_000, None)).0;
    let once = || append_to(waiting(None), APPEND);
    assert_break_stops_current(once(), 3, 10);
    assert_break_stops_current(reach(once(), 10), 3, 10);

    let twice = || append_to(once(), APPEND);
    let twice_reached = || append_to(reach(once(), 10), APPEND);
    for pressed in [3, 10] {
        assert_break_stops_current(twice(), pressed, 11);
        assert_break_stops_current(twice_reached(), pressed, 11);
    }
}

/// 待ちが始まる前のトークと、今のトークより後の番号を指す中断は、引き継いだ待ちの間でも止めない。
#[test]
fn a_break_naming_a_talk_outside_the_carried_wait_stops_nothing() {
    for pressed in [2, 11] {
        assert_break_is_other_talk(append_to(waiting(None), APPEND), pressed);
    }
}

/// 引き継ぎの無い台本では、前のトークの番号を指す中断は止めない（自分の選択肢を待っていても同じ）。
#[test]
fn a_break_naming_the_previous_talk_without_a_carry_stops_nothing() {
    let plain = || append_to(waiting(None), PLAIN);
    assert_break_is_other_talk(plain(), 3);
    let own_wait = go(plain(), choice_waiting(10, &[CHOICE_ID], 2_000, None)).0;
    assert_break_is_other_talk(own_wait, 3);
}

/// 終了・切り替え・故障の掃除は、引き継いだ帳簿を残さない。
#[test]
fn shutdown_change_and_fault_clear_a_carried_wait() {
    let carried = || append_to(waiting(None), APPEND);
    let after_pending = |input| go(go(carried(), input).0, done(10, TalkEndReason::Ended)).0;
    let reason = CloseReason::User { scope: 0 };
    let down = Input::ShioriDown {
        kind: ShioriDownKind::HelperExited,
        reason: "手伝いが終わった".to_string(),
    };
    for (label, state) in [
        ("終了", after_pending(Input::CloseRequest { reason })),
        (
            "切り替え",
            after_pending(Input::ChangeGhost(change_request())),
        ),
        ("強制終了", go(carried(), Input::ForceQuit { reason }).0),
        ("故障", go(carried(), down).0),
        ("\\-", go(carried(), done(10, TalkEndReason::Quit)).0),
    ] {
        assert!(!matches!(state.phase, Phase::Steady { .. }), "{label}");
        assert!(state.choice.is_none(), "{label}");
    }
}

/// 翻訳の輸送路の失敗と、翻訳を預けている間の強制終了は、控えも捨てる。
#[test]
fn a_fault_or_force_quit_during_translation_drops_the_kept_ledger() {
    let failure = Input::TranslateDone(Err(ShioriFailure::Timeout("切れた".to_string())));
    let force = Input::ForceQuit {
        reason: CloseReason::User { scope: 0 },
    };
    for input in [failure, force] {
        let (state, _) = go(waiting(None), mcp_send(APPEND));
        assert!(state.choice_left.is_some());
        let mut out = None;
        let events = capture(|| out = Some(go(state, input)));
        let (state, _) = out.expect("進めた結果");
        assert!(matches!(state.phase, Phase::Unloading { .. }));
        assert!(state.choice.is_none() && state.choice_left.is_none());
        logged_once(&events, Level::TRACE, "choice_ledger_cleared");
    }
}

/// 引き継いだ待ち（追記の字の途中）へ、追記でない台本が届いたら、待ちは終わる。
#[test]
fn a_plain_script_ends_a_carried_wait_before_it_is_reached() {
    for script in [r"\e", PLAIN] {
        let carried = append_to(waiting(None), APPEND);
        assert_carried(&carried, 10, &[CHOICE_ID], None);
        let (state, actions) = deliver(carried, Route::McpSend, script, script);
        let start = started(&actions).expect("再生の開始");
        assert_eq!(start.meta.choice_carry, None, "{script}");
        assert!(state.choice.is_none(), "{script}");
        assert_no_choice_events_follow(state, &cfg());
    }
}

/// 控えへ移るのは入力待ちの帳簿だけ。選んだ後・時間切れの返事待ちの帳簿は、追記の台本でも移らない。
#[test]
fn only_a_waiting_ledger_is_kept_for_the_next_talk() {
    let cascading = go(waiting(None), choose(CHOICE_ID)).0;
    let timing_out = go(
        waiting(Some(delta_ms(1_000))),
        Input::ChoiceTimeoutDue { now: at_ms(2_000) },
    )
    .0;
    assert!(matches!(
        cascading.choice.as_ref().map(|ledger| &ledger.phase),
        Some(ChoicePhase::Cascading { .. })
    ));
    assert!(matches!(
        timing_out.choice.as_ref().map(|ledger| &ledger.phase),
        Some(ChoicePhase::TimeoutInFlight)
    ));
    for (label, state) in [("選んだ後", cascading), ("時間切れの返事待ち", timing_out)]
    {
        let (state, _) = go(state, mcp_send(APPEND));
        assert!(state.translate.is_some(), "{label}: 翻訳へ預けている");
        assert!(state.choice_left.is_none(), "{label}: 控えへ移さない");
        let (state, actions) = translate(state, APPEND);
        assert_eq!(
            started(&actions).expect("再生の開始").meta.choice_carry,
            None,
            "{label}"
        );
        assert!(state.choice.is_none(), "{label}");
    }
}

#[path = "choice_release_tests.rs"]
mod release_tests;
