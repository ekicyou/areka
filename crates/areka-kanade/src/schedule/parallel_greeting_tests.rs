//! 起動・終了・切り替えの挨拶の返事がパラレルの 1 本だったときの分け（最上位の `step` から通す）。
//!
//! 主のトークの側の期待値は、挨拶の台本が 1 つも返らなかった走りの状態と一括から取る。

use crate::change::{BootOrigin, ChangedFrom};
use crate::host_post::PostOptions;
use crate::msg::{CloseReason, KanadeConfig, ShioriCall, ShioriOutcome};
use crate::schedule::log_capture::{CapturedEvent, step_capturing};
use crate::schedule::sstp::SstpAsk;
use crate::schedule::translate_test_support::{
    change_request, config, fingerprint, steady_none, warn_or_above,
};
use crate::schedule::{Action, Input, Phase, State, script_log, step};
use crate::status::ExecutionStatus;
use crate::talk::{ScriptOrigin, StartTalk};
use areka_talk::SecurityLevel;
use dola::time::testing::at_ms;

const PARALLEL: &str = r"\![parallel]\0\s[5]\_w[300]\s[0]\e";

/// 挨拶の GET を送って返事を待っている所と、その返事の後の決まり。
struct Entrance {
    event: &'static str,
    config: KanadeConfig,
    make: fn(&KanadeConfig) -> State,
    /// 挨拶の台本が 1 つも返らない走りで、204 を返す回数。
    silent_replies: usize,
    phase: &'static str,
    actions: &'static [&'static str],
}

fn reply(outcome: ShioriOutcome) -> Input {
    Input::ShioriReply {
        outcome,
        origin: "test",
    }
}

fn parallel_reply(level: SecurityLevel) -> Input {
    reply(ShioriOutcome::Value(PARALLEL.to_string(), level))
}

fn drive(
    state: State,
    inputs: impl IntoIterator<Item = Input>,
    config: &KanadeConfig,
) -> (State, Vec<Action>) {
    inputs
        .into_iter()
        .fold((state, Vec::new()), |(state, _), input| {
            step(state, input, config)
        })
}

/// 起動の挨拶の返事待ち（根が在れば根、無ければ `OnBoot`）。
fn booting(config: &KanadeConfig) -> State {
    let inputs = [
        Input::Boot,
        reply(ShioriOutcome::Notified),
        reply(ShioriOutcome::NoContent),
    ];
    drive(State::initial(), inputs, config).0
}

/// [`booting`] の根へ 204 を返した後の `OnBoot` の返事待ち。
fn booting_past_root(config: &KanadeConfig) -> State {
    step(booting(config), reply(ShioriOutcome::NoContent), config).0
}

/// 起動の間に終了の要求と、列で待つ台本が届いている。
fn booting_with_waiters(config: &KanadeConfig) -> State {
    step(
        booting_with_queue(config),
        Input::CloseRequest {
            reason: CloseReason::System,
        },
        config,
    )
    .0
}

fn booting_with_queue(config: &KanadeConfig) -> State {
    let options = PostOptions {
        nobreak: true,
        notranslate: true,
        strict: false,
    };
    let send = Input::SstpSend {
        script: r"\0待った\e".to_string(),
        ask: SstpAsk::post(options, None, "SEND"),
    };
    let state = step(booting(config), send, config).0;
    assert_eq!(state.waits.entries().count(), 1, "列で待っている");
    state
}

fn closing(reason: CloseReason, config: &KanadeConfig) -> State {
    step(steady_none(), Input::CloseRequest { reason }, config).0
}

fn changing(config: &KanadeConfig) -> State {
    step(steady_none(), Input::ChangeGhost(change_request()), config).0
}

fn yielded(reason: CloseReason, config: &KanadeConfig) -> State {
    step(changing(config), Input::CloseRequest { reason }, config).0
}

fn boot_config(first_boot: bool, boot_origin: BootOrigin) -> KanadeConfig {
    KanadeConfig {
        first_boot,
        boot_origin,
        boot_record: Some(Box::new(|| {})),
        ..config()
    }
}

fn entrances() -> Vec<Entrance> {
    let from = || ChangedFrom {
        sakura_name: "かなで".to_string(),
        script: r"\0じゃあね\e".to_string(),
        name: "Kanade Ghost".to_string(),
        dir: r"C:\areka\ghost\kanade".to_string(),
    };
    let boot = |event, first_boot, origin, make, silent_replies| Entrance {
        event,
        config: boot_config(first_boot, origin),
        make,
        silent_replies,
        phase: "BootVersion",
        actions: &["parallel", "notify basewareversion"],
    };
    let leave = |event, make, silent_replies| Entrance {
        event,
        config: config(),
        make,
        silent_replies,
        phase: "Unloading close_silent",
        actions: &["parallel", "unload"],
    };
    let yielding = |make, phase, actions| Entrance {
        event: "OnGhostChanging",
        config: config(),
        make,
        silent_replies: 1,
        phase,
        actions,
    };
    vec![
        boot("OnFirstBoot", true, BootOrigin::Plain, booting, 2),
        boot(
            "OnGhostChanged",
            false,
            BootOrigin::ChangedFrom(from()),
            booting,
            2,
        ),
        boot(
            "OnGhostCalled",
            false,
            BootOrigin::Called(from()),
            booting,
            2,
        ),
        boot(
            "OnUpdateComplete",
            false,
            BootOrigin::Updated {
                id: "OnUpdateComplete",
                references: vec!["changed".to_string()],
            },
            booting,
            1,
        ),
        boot("OnBoot", false, BootOrigin::Plain, booting, 1),
        boot("OnBoot", true, BootOrigin::Plain, booting_past_root, 1),
        boot(
            "OnFirstBoot",
            true,
            BootOrigin::Plain,
            booting_with_queue,
            2,
        ),
        boot(
            "OnFirstBoot",
            true,
            BootOrigin::Plain,
            booting_with_waiters,
            2,
        ),
        leave("OnClose", |c| closing(CloseReason::User { scope: 0 }, c), 1),
        leave(
            "OnCloseAll",
            |c| closing(CloseReason::UserAll { scope: 0 }, c),
            2,
        ),
        leave("OnCloseAll", |c| closing(CloseReason::SystemAll, c), 2),
        leave(
            "OnClose",
            |c| {
                step(
                    closing(CloseReason::SystemAll, c),
                    reply(ShioriOutcome::NoContent),
                    c,
                )
                .0
            },
            1,
        ),
        leave("OnGhostChanging", changing, 2),
        leave(
            "OnClose",
            |c| step(changing(c), reply(ShioriOutcome::NoContent), c).0,
            1,
        ),
        yielding(
            |c| yielded(CloseReason::User { scope: 0 }, c),
            "ClosePending",
            &["parallel", "get OnClose"],
        ),
        yielding(
            |c| yielded(CloseReason::SystemAll, c),
            "CloseAllPending",
            &["parallel", "get OnCloseAll"],
        ),
    ]
}

fn phase_of(state: &State) -> String {
    let label = crate::schedule::phase_label(&state.phase);
    match &state.phase {
        Phase::Unloading { cause } => format!("{label} {}", cause.label()),
        _ => label.to_string(),
    }
}

/// 一括の並びの綴り（トークの番号は除く）。
fn names(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            Action::StartTalk(start) => format!("talk {}", start.script),
            Action::StartParallel(_) => "parallel".to_string(),
            Action::ShioriRequest(ShioriCall::Get { id, .. }) => format!("get {}", id.as_str()),
            Action::ShioriRequest(ShioriCall::Notify { id, .. }) => {
                format!("notify {}", id.as_str())
            }
            Action::ShioriUnload => "unload".to_string(),
            Action::Translate(_) => "translate".to_string(),
            Action::Notice(notice) => format!("notice {notice:?}"),
            Action::RecordBoot => "record_boot".to_string(),
            Action::StopSelf => "stop".to_string(),
            _ => "other".to_string(),
        })
        .collect()
}

/// 往復の Reference と Status の綴り。
fn calls(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::ShioriRequest(
                ShioriCall::Get {
                    references, status, ..
                }
                | ShioriCall::Notify {
                    references, status, ..
                },
            ) => Some(format!("{references:?} {status:?}")),
            _ => None,
        })
        .collect()
}

/// 番号の数え手を除いた、主のトークの側の状態の綴り。
fn main_side(state: &mut State) -> String {
    let next = std::mem::take(&mut state.next_talk_id);
    let text = format!(
        "{} cause={} pending={:?} handoff={:?} closing={:?} boot_watch={} now={:?} waits={} decided={} status={:?}",
        fingerprint(state),
        phase_of(state),
        state.pending_close.map(CloseReason::as_ref_str),
        state
            .change
            .as_ref()
            .map(|c| (c.req.target.name.clone(), c.script.clone())),
        state.talk_record.closing,
        state.talk_record.boot.is_some(),
        state.last_now,
        state.waits.entries().count(),
        state.completes.pending.len(),
        ExecutionStatus::derive(&state.snapshot()),
    );
    state.next_talk_id = next;
    text
}

fn start_of(actions: &[Action]) -> &StartTalk {
    match actions {
        [Action::StartParallel(start), ..] => start,
        _ => panic!("一括の先頭はパラレルの開始のはず: {:?}", names(actions)),
    }
}

fn script_records(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter(|e| e.target == script_log::TARGET)
        .map(|e| {
            (
                e.message.clone().unwrap_or_default(),
                e.fields.get("label").cloned().unwrap_or_default(),
            )
        })
        .collect()
}

/// 挨拶の後の手続き（どの入口でも停止まで届く並び）。
fn follow_ups(phase: &str) -> Vec<Input> {
    let tick = |ms| Input::Tick { now: at_ms(ms) };
    let unloaded = || reply(ShioriOutcome::Unloaded);
    let silent = || reply(ShioriOutcome::NoContent);
    match phase {
        "BootVersion" => vec![
            reply(ShioriOutcome::Notified),
            tick(1_000),
            silent(),
            tick(2_000),
            silent(),
            Input::ForceQuit {
                reason: CloseReason::System,
            },
            unloaded(),
        ],
        "ClosePending" => vec![tick(2_000), silent(), unloaded()],
        "CloseAllPending" => vec![tick(2_000), silent(), silent(), unloaded()],
        _ => vec![tick(2_000), unloaded()],
    }
}

/// どの挨拶の返事でも、続きの段を送らずに挨拶の台本が無いときの相へ進み、流れの開始を一括の先頭に置く。
#[test]
fn a_parallel_greeting_goes_where_no_greeting_goes() {
    for entrance in entrances() {
        let Entrance {
            event,
            config,
            make,
            silent_replies,
            phase,
            actions: expected,
        } = &entrance;
        let state = make(config);
        assert_eq!(
            state.reply_source.as_ref().map(|s| s.id.as_str()),
            Some(*event),
            "前提: {event} の返事を待っている"
        );
        let number = state.next_talk_id;
        let silent = std::iter::repeat_with(|| reply(ShioriOutcome::NoContent));
        let (mut silent_state, silent_actions) =
            drive(make(config), silent.take(*silent_replies), config);

        let (mut state, actions, events) =
            step_capturing(state, parallel_reply(SecurityLevel::Local), config);

        assert_eq!(phase_of(&state), *phase, "{event}: 進む相");
        assert_eq!(names(&actions), *expected, "{event}: 返る一括");
        let start = start_of(&actions);
        assert_eq!(start.talk_id.0, number, "{event}: 新しい番号");
        assert_eq!(state.next_talk_id, number + 1, "{event}: 番号は 1 つだけ");
        assert_eq!(start.script, PARALLEL, "{event}: 翻訳を挟まない");
        assert_eq!(start.origin, ScriptOrigin::GHOST, "{event}: 出どころ");
        assert_eq!(
            script_records(&events),
            [(PARALLEL.to_string(), script_log::event_label(event))],
            "{event}: 台本の記録は 1 件"
        );
        assert!(warn_or_above(&events).is_empty(), "{event}: 正常な道");

        assert_eq!(names(&actions[1..]), names(&silent_actions), "{event}");
        assert_eq!(calls(&actions), calls(&silent_actions), "{event}: 往復");
        assert_eq!(
            main_side(&mut state),
            main_side(&mut silent_state),
            "{event}: 主のトークの側は、挨拶の台本が無いときと同じ"
        );

        // 後で始まる列の台本の番号をそろえる。
        silent_state.next_talk_id = state.next_talk_id;
        for (i, (input, same)) in follow_ups(phase)
            .into_iter()
            .zip(follow_ups(phase))
            .enumerate()
        {
            let (next, actions) = step(state, input, config);
            let (silent_next, silent_actions) = step(silent_state, same, config);
            (state, silent_state) = (next, silent_next);
            assert_eq!(names(&actions), names(&silent_actions), "{event}: 続き {i}");
            assert_eq!(calls(&actions), calls(&silent_actions), "{event}: 続き {i}");
            assert_eq!(
                main_side(&mut state),
                main_side(&mut silent_state),
                "{event}: 続き {i}"
            );
        }
        assert_eq!(phase_of(&state), "Stopped", "{event}: 停止まで進む");
    }
}

/// 返事の `SecurityLevel` は、挨拶のパラレルの 1 本にも効く。
#[test]
fn an_external_reply_lowers_the_parallel_greeting() {
    for entrance in entrances() {
        let state = (entrance.make)(&entrance.config);
        let (_, actions) = step(
            state,
            parallel_reply(SecurityLevel::External),
            &entrance.config,
        );
        assert_eq!(
            start_of(&actions).origin,
            ScriptOrigin::GHOST.lowered_by(SecurityLevel::External),
            "{}",
            entrance.event
        );
    }
}

/// 強制終了・故障で降ろし始めた後に届いた挨拶の返事は、降ろす返事のまま扱い、流れを始めない。
#[test]
fn a_greeting_after_the_unload_began_starts_nothing() {
    for entrance in entrances() {
        let (state, _) = step(
            (entrance.make)(&entrance.config),
            Input::ForceQuit {
                reason: CloseReason::SystemAll,
            },
            &entrance.config,
        );
        let (state, actions) = step(
            state,
            parallel_reply(SecurityLevel::Local),
            &entrance.config,
        );
        assert_eq!(names(&actions), ["stop"], "{}", entrance.event);
        assert_eq!(phase_of(&state), "Stopped", "{}", entrance.event);
    }
}
