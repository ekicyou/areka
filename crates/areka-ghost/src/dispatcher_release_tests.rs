//! 区切りを解く指示（`ReleaseWait`）を話しているトークへ中継する檻。

use super::choice_tests::{close_and_join, occupy, release, spawn_probe_talk, state_fixture};
use super::*;
use crate::test_log_capture::{assert_logged_event, capture};
use crate::test_support::test_system_vars;
use areka_sakura::contract::{ScriptOrigin, TalkCue, TalkEndReason};
use areka_talk::{FlowId, ParallelId, ReleaseLine, TalkMeta};
use dola::time::testing::at_ms;
use std::sync::mpsc;
use std::time::Duration;
use tracing::Level;

/// 受け箱へ入った順のまま、解きの指示も話しているトークへ届く。
#[test]
fn release_wait_is_relayed_to_active_talk_in_inbox_order() {
    let mut fx = state_fixture();
    let talk_id = TalkId(41);
    let (handle, obs) = spawn_probe_talk();
    occupy(&mut fx.state, talk_id, handle);

    for msg in [
        DispatcherMsg::ResolveChoice {
            talk_id,
            id: "a".to_string(),
        },
        DispatcherMsg::ReleaseWait {
            flow: FlowId::Main(talk_id),
            at: at_ms(1200),
        },
        DispatcherMsg::ResolveChoice {
            talk_id,
            id: "b".to_string(),
        },
    ] {
        fx.feed(msg);
    }

    let got: Vec<String> = (0..3)
        .map(
            |_| match obs.recv_timeout(Duration::from_secs(5)).expect("relay") {
                SakuraMsg::ResolveChoice { id } => format!("resolve:{id}"),
                SakuraMsg::ReleaseWait { talk_id, at } => {
                    assert_eq!(at, at_ms(1200));
                    format!("release:{}", talk_id.0)
                }
                _ => "other".to_string(),
            },
        )
        .collect();
    assert_eq!(got, ["resolve:a", "release:41", "resolve:b"]);

    release(&mut fx.state);
}

/// 話しているトークが無いときの解きは捨てて `release_wait_stale` を残す。
#[test]
fn release_wait_without_active_talk_is_discarded() {
    let mut fx = state_fixture();

    let events = capture(|| {
        fx.feed(DispatcherMsg::ReleaseWait {
            flow: FlowId::Main(TalkId(42)),
            at: at_ms(0),
        });
    });

    assert_logged_event(
        &events,
        Level::DEBUG,
        "areka_ghost::dispatcher",
        "release_wait_stale",
    );
    assert!(fx.kanade_rx.try_recv().is_err());
}

/// パラレルの流れ宛ての解きは、番号が話しているトークと同じでも中継せず `release_wait_stale` を残す。
#[test]
fn release_wait_for_a_parallel_flow_is_discarded() {
    let talk_id = TalkId(43);
    for id in [
        ParallelId::Script(talk_id),
        ParallelId::Section {
            talk: talk_id,
            index: 1,
        },
    ] {
        let mut fx = state_fixture();
        let (handle, obs) = spawn_probe_talk();
        occupy(&mut fx.state, talk_id, handle);

        let events = capture(|| {
            fx.feed(DispatcherMsg::ReleaseWait {
                flow: FlowId::Parallel(id),
                at: at_ms(1200),
            });
        });
        fx.feed(DispatcherMsg::ResolveChoice {
            talk_id,
            id: "after".to_string(),
        });

        assert!(
            matches!(
                obs.recv_timeout(Duration::from_secs(5)).expect("relay"),
                SakuraMsg::ResolveChoice { .. }
            ),
            "{id:?} の解きを中継しない"
        );
        assert_logged_event(
            &events,
            Level::DEBUG,
            "areka_ghost::dispatcher",
            "release_wait_stale",
        );
        release(&mut fx.state);
    }
}

/// 移動の合図を受けたら、起動の時に渡された送り口で自分のトークの区切りを解く受け口。
struct ReleasingSink {
    line: Option<ReleaseLine>,
    talk: Option<TalkId>,
}

impl CueSink for ReleasingSink {
    fn emit(&mut self, cue: TalkCue) {
        let is_move = cue
            .command
            .as_command_carrier()
            .is_some_and(|(name, _)| name == "move");
        if let (true, Some(line), Some(talk)) = (is_move, &self.line, self.talk) {
            line.send(FlowId::Main(talk), cue.fire_time)
                .expect("dispatcher は動いている");
        }
    }
}

impl BootCueSink for ReleasingSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(ReleasingSink {
            line: self.line.clone(),
            talk: None,
        })
    }

    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.talk = Some(talk_id);
    }

    fn bind_release_line(&mut self, line: &ReleaseLine) {
        self.line = Some(line.clone());
    }
}

/// dispatcher は起動の時に受け口へ送り口を渡し、その送り口の解く指示が受け箱を通って待っているトークに届く。
#[test]
fn bound_release_line_resumes_the_waiting_talk() {
    let (kanade_tx, kanade_rx) = mpsc::channel::<KanadeMsg>();
    let (tx, handle) = spawn_dispatcher(
        kanade_tx,
        vec![Box::new(ReleasingSink {
            line: None,
            talk: None,
        })],
        test_system_vars(),
        None,
    );
    let talk_id = TalkId(61);
    tx.send(DispatcherMsg::Start(StartTalk::new(
        talk_id,
        r"\![move,--X=1,--event=OnDone]A\e",
    )))
    .expect("send Start");

    let mut done = None;
    for step in 0..50 {
        tx.send(DispatcherMsg::Tick {
            now: at_ms(1_000 + step * 100),
        })
        .expect("send Tick");
        if let Ok(KanadeMsg::TalkDone(d)) = kanade_rx.recv_timeout(Duration::from_millis(100)) {
            done = Some(d);
            break;
        }
    }
    let done = done.expect("区切りが解けてトークが終わるべき");
    assert_eq!(done.talk_id, talk_id);
    assert_eq!(done.reason, TalkEndReason::Ended);

    close_and_join(&tx, handle);
}
