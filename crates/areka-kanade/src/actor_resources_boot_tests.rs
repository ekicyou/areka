//! 起動の先読みで既定位置の語を聞いて通知する殻の決定論テスト。

use super::*;
use crate::actor::spawn_kanade_with_stop_sink;
use crate::change::{BootOrigin, KanadeNotice, ReloadScope};
use crate::msg::{KanadeConfig, KanadeMsg, ShioriCall, ShioriFailure, ShioriOutcome};
use crate::schedule::log_capture::{capture, logged_once};
use crate::schedule::resource_id::BOOT_DEFAULT_POSITION_IDS;
use crate::schedule::translate_test_support::config;
use crate::status::ExecutionSnapshot;
use crate::talk::TalkCommand;
use std::sync::mpsc;
use std::thread;
use tracing::Level;

#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Get(String),
    Notice(Vec<(String, String)>),
}

fn reply_for(id: &str) -> ShioriOutcome {
    match id {
        "username" => ShioriOutcome::Value("bob".to_owned(), areka_talk::SecurityLevel::Local),
        "sakura.defaultx" => {
            ShioriOutcome::Value("10".to_owned(), areka_talk::SecurityLevel::Local)
        }
        "kero.defaulty" => ShioriOutcome::Value(String::new(), areka_talk::SecurityLevel::Local),
        "char1.defaulttop" => {
            ShioriOutcome::Value("-5".to_owned(), areka_talk::SecurityLevel::Local)
        }
        "char0.defaultx" => ShioriOutcome::Failed(ShioriFailure::Ipc("切れた".to_owned())),
        _ => ShioriOutcome::NoContent,
    }
}

fn expected_values() -> Vec<(String, String)> {
    vec![
        ("sakura.defaultx".to_owned(), "10".to_owned()),
        ("char1.defaulttop".to_owned(), "-5".to_owned()),
    ]
}

/// 起動を 1 回流し、GET と既定位置の通知を届いた順に返す（通知は次の GET を受けた時点で汲む）。
fn boot_and_record(cfg: KanadeConfig, respond: fn(&str) -> ShioriOutcome) -> Vec<Seen> {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (notice_tx, notice_rx) = mpsc::channel::<KanadeNotice>();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let shiori = thread::spawn(move || {
        let mut seen = Vec::new();
        let drain = |seen: &mut Vec<Seen>| {
            for notice in notice_rx.try_iter() {
                if let KanadeNotice::DefaultPositions { values } = notice {
                    seen.push(Seen::Notice(values));
                }
            }
        };
        while let Ok(msg) = shiori_rx.recv() {
            drain(&mut seen);
            match msg {
                ShioriMsg::Request { call, reply } => {
                    let outcome = match &call {
                        ShioriCall::Get { id, .. } => {
                            seen.push(Seen::Get(id.as_str().to_owned()));
                            respond(id.as_str())
                        }
                        ShioriCall::Notify { .. } => ShioriOutcome::Notified,
                    };
                    let _ = reply.send(outcome);
                }
                ShioriMsg::Unload { reply } => {
                    let _ = reply.send(ShioriOutcome::Unloaded);
                }
                ShioriMsg::Close => break,
            }
        }
        drain(&mut seen);
        seen
    });
    let (kanade_tx, kanade) = spawn_kanade_with_stop_sink(
        cfg,
        shiori_tx,
        sakura_tx,
        Box::new(|_, _| {}),
        Some(notice_tx),
    );
    kanade_tx.send(KanadeMsg::Boot).expect("Boot を送る");
    kanade_tx.send(KanadeMsg::Close).expect("Close を送る");
    drop(kanade_tx);
    kanade.join().expect("kanade が止まる");
    shiori.join().expect("偽の SHIORI が止まる")
}

fn boot_gets() -> Vec<Seen> {
    BOOT_DEFAULT_POSITION_IDS
        .iter()
        .map(|id| Seen::Get(id.as_str().to_owned()))
        .collect()
}

#[test]
fn boot_default_position_ids_are_the_sixteen_allowed_words_in_scope_order() {
    let words = ["defaultx", "defaulty", "defaultleft", "defaulttop"];
    let expected: Vec<String> = ["sakura", "kero", "char0", "char1"]
        .iter()
        .flat_map(|scope| words.iter().map(move |w| format!("{scope}.{w}")))
        .collect();
    let got: Vec<&str> = BOOT_DEFAULT_POSITION_IDS
        .iter()
        .map(|id| id.as_str())
        .collect();
    assert_eq!(got, expected);
    assert!(BOOT_DEFAULT_POSITION_IDS.iter().all(ResourceId::is_allowed));
}

#[test]
fn plain_boot_asks_username_then_sixteen_words_and_notifies_before_on_boot() {
    let mut cfg = config();
    cfg.first_boot = false;
    let seen = boot_and_record(cfg, reply_for);

    let mut expected = vec![Seen::Get("username".to_owned())];
    expected.extend(boot_gets());
    expected.push(Seen::Notice(expected_values()));
    expected.push(Seen::Get("OnBoot".to_owned()));
    assert_eq!(seen.get(..expected.len()), Some(&expected[..]), "{seen:#?}");
}

#[test]
fn reload_boot_asks_the_same_sixteen_words_and_notifies_once() {
    let mut cfg = config();
    cfg.first_boot = false;
    cfg.boot_origin = BootOrigin::Reloaded {
        scope: ReloadScope::Ghost,
    };
    let seen = boot_and_record(cfg, reply_for);

    let mut expected = vec![Seen::Get("username".to_owned())];
    expected.extend(boot_gets());
    expected.push(Seen::Notice(expected_values()));
    assert_eq!(seen, expected);
}

#[test]
fn values_keep_only_non_empty_answers_and_log_asked_and_answered() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        while let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() {
            let ShioriCall::Get { id, .. } = &call else {
                panic!("既定位置の照会は GET だけ");
            };
            let _ = reply.send(reply_for(id.as_str()));
        }
    });
    let mut values = Vec::new();
    let events = capture(|| {
        values = boot_default_positions(&shiori_tx, &ExecutionSnapshot::INACTIVE);
    });
    drop(shiori_tx);
    fake.join().expect("偽の SHIORI が止まる");

    assert_eq!(values, expected_values());
    let line = logged_once(&events, Level::INFO, "boot_default_positions");
    assert_eq!(
        (
            line.fields.get("asked").map(String::as_str),
            line.fields.get("answered").map(String::as_str)
        ),
        (Some("16"), Some("2"))
    );
}

#[test]
fn every_word_without_a_value_still_sends_an_empty_set() {
    let mut cfg = config();
    cfg.first_boot = false;
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        while let Ok(ShioriMsg::Request { reply, .. }) = shiori_rx.recv() {
            let _ = reply.send(ShioriOutcome::NoContent);
        }
    });
    let values = boot_default_positions(&shiori_tx, &ExecutionSnapshot::INACTIVE);
    drop(shiori_tx);
    fake.join().expect("偽の SHIORI が止まる");
    assert_eq!(values, Vec::<(String, String)>::new());

    let seen = boot_and_record(cfg, |_| ShioriOutcome::NoContent);
    assert!(seen.contains(&Seen::Notice(Vec::new())), "{seen:#?}");
}
