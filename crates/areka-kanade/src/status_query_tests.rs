//! 状態の問い合わせの返事の決定論テスト（`status_query.rs` の兄弟）。

use areka_actor::reply_channel;

use super::{SCRIPT_BUSY, StatusQueryReply, answer, script_busy};
use crate::request_origin::RequestOrigin;
use crate::schedule::State;
use crate::schedule::translate::ScriptSource;
use crate::schedule::translate_test_support::{active, steady};
use crate::schedule::wait_queue::Waiting;
use crate::status::{BalloonBinding, ExecutionSnapshot, ExecutionStatus};
use crate::talk::{ScriptOrigin, TalkSender};

fn snapshot(talk_active: bool, choice_active: bool) -> ExecutionSnapshot {
    ExecutionSnapshot {
        talk_active,
        choice_active,
        ..ExecutionSnapshot::INACTIVE
    }
}

fn balloon(character_id: u32, balloon_id: u32) -> BalloonBinding {
    BalloonBinding {
        character_id,
        balloon_id,
    }
}

fn queued_script() -> Waiting {
    Waiting {
        script: "\\h次の台本\\e".to_string(),
        label: "SstpSend",
        origin: ScriptOrigin::HOST_POST,
        sender: TalkSender::Runner,
        strict: false,
        source: ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE),
        translate: false,
        command: "SEND",
        tagged: false,
        ticket: None,
    }
}

#[test]
fn script_busy_truth_table() {
    let rows = [
        (
            "枠あり・選択なし・列なし",
            snapshot(true, false),
            false,
            true,
        ),
        (
            "枠あり・選択あり・列なし",
            snapshot(true, true),
            false,
            false,
        ),
        ("枠なし・列あり", snapshot(false, false), true, true),
        ("選択あり・列あり", snapshot(true, true), true, true),
        ("全部なし", snapshot(false, false), false, false),
    ];
    for (what, snapshot, queued, expected) in rows {
        assert_eq!(script_busy(&snapshot, queued), expected, "{what}");
    }
}

#[test]
fn render_puts_script_busy_last_or_alone() {
    let talking_with_balloon = ExecutionStatus::derive(&ExecutionSnapshot {
        talk_active: true,
        balloons: vec![balloon(0, 0)],
        ..ExecutionSnapshot::INACTIVE
    });
    let empty = ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE);
    let rows = [
        (
            talking_with_balloon.clone(),
            true,
            "talking,balloon(0=0),scriptbusy",
        ),
        (empty.clone(), true, SCRIPT_BUSY),
        (talking_with_balloon, false, "talking,balloon(0=0)"),
        (empty, false, ""),
    ];
    for (status, script_busy, expected) in rows {
        let reply = StatusQueryReply {
            status,
            script_busy,
        };
        assert_eq!(reply.render(), expected);
    }
}

#[test]
fn answer_reports_script_busy_but_shiori_status_does_not() {
    let mut state: State = steady(active(1, "SstpSend"));
    state.external.balloons = vec![balloon(0, 0)];
    state.waits.push(queued_script());

    let (reply, receiver) = reply_channel::<StatusQueryReply>();
    answer(&state, reply);
    let answered = receiver
        .try_recv()
        .ok()
        .flatten()
        .expect("その場で答えが届く");

    let shiori = ExecutionStatus::derive(&state.snapshot());
    assert_eq!(answered.render(), "talking,balloon(0=0),scriptbusy");
    assert_eq!(answered.status, shiori);
    assert_eq!(shiori.render().as_deref(), Some("talking,balloon(0=0)"));
}

#[test]
fn answer_reports_queued_script_without_talking() {
    let mut state = steady(None);
    state.waits.push(queued_script());

    let (reply, receiver) = reply_channel::<StatusQueryReply>();
    answer(&state, reply);

    assert_eq!(
        receiver
            .try_recv()
            .ok()
            .flatten()
            .expect("その場で答えが届く")
            .render(),
        SCRIPT_BUSY
    );
}
