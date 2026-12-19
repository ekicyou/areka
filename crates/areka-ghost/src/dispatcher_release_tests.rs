//! 区切りを解く指示（`ReleaseWait`）を話しているトークへ中継する檻。

use super::choice_tests::{occupy, release, spawn_probe_talk, state_fixture};
use super::*;
use crate::test_log_capture::{assert_logged_event, capture};
use dola::time::testing::at_ms;
use std::time::Duration;
use tracing::Level;

/// 話し手への命令の順のまま、解きの指示も話しているトークへ届く（同じ線の FIFO）。
#[test]
fn release_wait_is_relayed_to_active_talk_in_command_order() {
    let mut fx = state_fixture();
    let talk_id = TalkId(41);
    let (handle, obs) = spawn_probe_talk();
    occupy(&mut fx.state, talk_id, handle);

    for command in [
        TalkCommand::ResolveChoice {
            talk_id,
            id: "a".to_string(),
        },
        TalkCommand::ReleaseWait {
            talk_id,
            at: at_ms(1200),
        },
        TalkCommand::ResolveChoice {
            talk_id,
            id: "b".to_string(),
        },
    ] {
        fx.feed(DispatcherMsg::from(command));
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
            talk_id: TalkId(42),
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
