//! 起動の挨拶の選択肢の待ちが、`basewareversion` の返事より先に受信箱へ着いても捨てられないことの檻。

use std::sync::mpsc;
use std::thread;

use super::spawn_kanade;
use crate::msg::{ChoiceInput, KanadeConfig, KanadeMsg, ShioriCall, ShioriMsg, ShioriOutcome};
use crate::schedule::translate_test_support::config;
use crate::talk::{TalkCommand, TalkId};
use areka_talk::SecurityLevel;
use dola::time::testing::at_ms;

const GREETING: &str = r"\q[選ぶ,OnPicked]\e";

/// 挨拶を `greeter` で返して起動し、`basewareversion` に答える前に選択肢の待ちと選択を投函する。
/// 再生へ届いた指示を返す。
fn boot_with_an_early_choice(first_boot: bool, greeter: &'static str) -> Vec<TalkCommand> {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();
    let config = KanadeConfig {
        first_boot,
        ..config()
    };
    let (kanade_tx, kanade) = spawn_kanade(config, shiori_tx, sakura_tx, Box::new(|_, _| {}));
    let early = kanade_tx.clone();
    let shiori = thread::spawn(move || {
        for msg in shiori_rx {
            let ShioriMsg::Request { call, reply } = msg else {
                break;
            };
            let outcome = match &call {
                ShioriCall::Get { id, .. } if id.as_str() == greeter => {
                    ShioriOutcome::Value(GREETING.to_string(), SecurityLevel::Local)
                }
                ShioriCall::Get { .. } => ShioriOutcome::NoContent,
                ShioriCall::Notify { id, .. } => {
                    if id.as_str() == "basewareversion" {
                        for msg in [
                            KanadeMsg::ChoiceWaiting {
                                talk_id: TalkId(1),
                                choice_ids: vec!["OnPicked".to_string()],
                                display_end: at_ms(0),
                                timeout_directive: None,
                            },
                            KanadeMsg::Choice(ChoiceInput {
                                id: "OnPicked".to_string(),
                                label: "選ぶ".to_string(),
                                scope: 0,
                                references: Vec::new(),
                            }),
                            KanadeMsg::Close,
                        ] {
                            early.send(msg).expect("kanade is alive");
                        }
                    }
                    ShioriOutcome::Notified
                }
            };
            let _ = reply.send(outcome);
        }
    });
    kanade_tx.send(KanadeMsg::Boot).expect("kanade is alive");
    kanade.join().expect("kanade joins");
    shiori.join().expect("fake shiori joins");
    sakura_rx.iter().collect()
}

#[test]
fn a_greeting_choice_waiting_before_the_baseware_reply_can_be_picked() {
    for (first_boot, greeter) in [(true, "OnFirstBoot"), (true, "OnBoot"), (false, "OnBoot")] {
        let commands = boot_with_an_early_choice(first_boot, greeter);
        assert!(
            matches!(
                commands.as_slice(),
                [
                    TalkCommand::Start(start),
                    TalkCommand::ResolveChoice { talk_id, id },
                ] if start.talk_id == TalkId(1) && *talk_id == TalkId(1) && id == "OnPicked"
            ),
            "first_boot={first_boot} {greeter}: {commands:?}"
        );
    }
}
