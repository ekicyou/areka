use super::*;
use crate::msg::{ShioriCall, ShioriFailure, ShioriOutcome};
use crate::schedule::resource_id::ResourceId;
use crate::schedule::{ActiveTalk, TermCause};
use crate::talk::TalkId;
use areka_actor::reply_channel;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;

fn active_talk() -> ActiveTalk {
    ActiveTalk {
        talk_id: TalkId(7),
        origin: "test",
        script: String::new(),
        spoken: None,
    }
}

/// 運行フェーズの全種類（会話の有無で形が変わるものは両方）。
fn all_phases() -> Vec<Phase> {
    vec![
        Phase::Idle,
        Phase::BootInit,
        Phase::BootPrefetch,
        Phase::BootType,
        Phase::BootMain,
        Phase::BootVersion { talk: None },
        Phase::BootVersion {
            talk: Some(active_talk()),
        },
        Phase::Steady { talk: None },
        Phase::Steady {
            talk: Some(active_talk()),
        },
        Phase::ClosePending { then: None },
        Phase::CloseTalkWait {
            talk_id: TalkId(7),
            deadline: None,
        },
        Phase::ChangePending,
        Phase::ChangeTalkWait {
            talk_id: TalkId(7),
            deadline: None,
        },
        Phase::ChangeClosePending,
        Phase::ChangeCloseTalkWait {
            talk_id: TalkId(7),
            deadline: None,
        },
        Phase::Unloading {
            cause: TermCause::Quit,
        },
        Phase::Unloading {
            cause: TermCause::Fault(crate::msg::ShioriFault::unknown()),
        },
        Phase::Stopped,
    ]
}

/// 期待値の表。wildcard を置かないので、`Phase` に種類が増えたらここでの判断が
/// コンパイル時に要求される（新しいフェーズを黙って「照会できる」にしない）。
fn expected_queryable(phase: &Phase) -> bool {
    match phase {
        Phase::Steady { .. } => true,
        Phase::Idle
        | Phase::BootInit
        | Phase::BootPrefetch
        | Phase::BootType
        | Phase::BootMain
        | Phase::BootVersion { .. }
        | Phase::ClosePending { .. }
        | Phase::CloseTalkWait { .. }
        | Phase::ChangePending
        | Phase::ChangeTalkWait { .. }
        | Phase::ChangeClosePending
        | Phase::ChangeCloseTalkWait { .. }
        | Phase::Unloading { .. }
        | Phase::Stopped => false,
    }
}

fn state_in(phase: Phase) -> State {
    let mut state = State::initial();
    state.phase = phase;
    state
}

/// 会話できる状態（`Steady`）だけが照会できる（終了中は既定名）。
#[test]
fn only_steady_is_queryable() {
    for phase in &all_phases() {
        assert_eq!(
            queryable(phase),
            expected_queryable(phase),
            "フェーズごとの照会可否が期待と違う"
        );
    }
}

/// SHIORI 応答から照会結果への写像（3 分岐＋想定外・起動の先読みも同じ関数を呼ぶ）。
#[test]
fn shiori_outcome_maps_onto_resource_outcome() {
    assert_eq!(
        outcome_of(
            &ResourceId::Fixed("readmebutton.caption"),
            ShioriOutcome::Value("x".into(), areka_talk::SecurityLevel::Local)
        ),
        ResourceOutcome::Value("x".into())
    );
    // 空文字の 200 は値のまま返す（既定名へ倒すのは受け手の解釈）。
    assert_eq!(
        outcome_of(
            &ResourceId::Fixed("readmebutton.caption"),
            ShioriOutcome::Value(String::new(), areka_talk::SecurityLevel::Local)
        ),
        ResourceOutcome::Value(String::new())
    );
    assert_eq!(
        outcome_of(
            &ResourceId::Fixed("readmebutton.caption"),
            ShioriOutcome::NoContent
        ),
        ResourceOutcome::NoContent
    );
    let failure = ShioriFailure::Timeout("1000ms".into());
    let reason = failure.to_string();
    assert_eq!(
        outcome_of(
            &ResourceId::Fixed("readmebutton.caption"),
            ShioriOutcome::Failed(failure)
        ),
        ResourceOutcome::Failed(reason)
    );
    for unexpected in [ShioriOutcome::Notified, ShioriOutcome::Unloaded] {
        assert_eq!(
            outcome_of(&ResourceId::Fixed("readmebutton.caption"), unexpected),
            ResourceOutcome::Failed("unexpected".into())
        );
    }
}

/// 会話できない状態では SHIORI へ 1 通も送らず、全件「値なし」を同順・同長で 1 回返す。
#[test]
fn non_queryable_phase_answers_no_content_without_touching_shiori() {
    for phase in all_phases().into_iter().filter(|p| !expected_queryable(p)) {
        let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
        let (reply_tx, reply_rx) = reply_channel();
        answer(
            &state_in(phase),
            &shiori_tx,
            vec![
                ResourceId::Fixed("readmebutton.caption"),
                ResourceId::Fixed("sakura.popupmenu.visible"),
            ],
            reply_tx,
        );
        assert_eq!(
            reply_rx.recv().expect("応答は必ず 1 回返る"),
            vec![
                (
                    ResourceId::Fixed("readmebutton.caption"),
                    ResourceOutcome::NoContent
                ),
                (
                    ResourceId::Fixed("sakura.popupmenu.visible"),
                    ResourceOutcome::NoContent
                ),
            ]
        );
        assert!(
            matches!(shiori_rx.try_recv(), Err(TryRecvError::Empty)),
            "会話できない状態では SHIORI へ送らない"
        );
    }
}

/// 会話できる状態では id ごとに往復する。許可されない id はその id だけ失敗になり、
/// 残りは答えが返る（同順・同長）。
#[test]
fn steady_round_trips_each_id_and_rejects_only_the_disallowed_one() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        let mut seen = Vec::new();
        while let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() {
            let ShioriCall::Get { id, status, .. } = call else {
                panic!("リソース照会は GET");
            };
            seen.push((id.as_str().to_string(), status.render()));
            let _ = reply.send(ShioriOutcome::Value(
                format!("<{}>", id.as_str()),
                areka_talk::SecurityLevel::Local,
            ));
        }
        seen
    });
    let (reply_tx, reply_rx) = reply_channel();
    answer(
        &state_in(Phase::Steady {
            talk: Some(active_talk()),
        }),
        &shiori_tx,
        vec![
            ResourceId::Fixed("closebutton.caption"),
            ResourceId::Fixed("notaresource"),
            ResourceId::Fixed("username"),
        ],
        reply_tx,
    );
    drop(shiori_tx);
    let replied = reply_rx.recv().expect("応答は必ず 1 回返る");
    assert_eq!(replied.len(), 3, "入力と同じ長さ");
    assert_eq!(
        replied[0],
        (
            ResourceId::Fixed("closebutton.caption"),
            ResourceOutcome::Value("<closebutton.caption>".into())
        )
    );
    assert_eq!(replied[1].0, ResourceId::Fixed("notaresource"));
    assert!(
        matches!(&replied[1].1, ResourceOutcome::Failed(why) if why.contains("notaresource")),
        "許可されない id はその id だけ失敗になる: {:?}",
        replied[1].1
    );
    assert_eq!(
        replied[2],
        (
            ResourceId::Fixed("username"),
            ResourceOutcome::Value("<username>".into())
        )
    );
    // 許可されない id は SHIORI へ出ていない。Status は現在の状態（会話中）から導出される。
    assert_eq!(
        fake.join().expect("偽 SHIORI は panic しない"),
        vec![
            (
                "closebutton.caption".to_string(),
                Some("talking".to_string())
            ),
            ("username".to_string(), Some("talking".to_string())),
        ]
    );
}

/// ゴーストが「バルーン位置初期化」の項目名を返したとき、その名前が引ける
/// （許可表の 14 名目）。
#[test]
fn reset_balloon_position_caption_is_looked_up_from_the_ghost() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() else {
            panic!("照会が SHIORI へ届かない");
        };
        let ShioriCall::Get { id, .. } = call else {
            panic!("リソース照会は GET");
        };
        let _ = reply.send(ShioriOutcome::Value(
            "吹き出しを戻す".into(),
            areka_talk::SecurityLevel::Local,
        ));
        id.as_str().to_string()
    });
    let (reply_tx, reply_rx) = reply_channel();
    answer(
        &state_in(Phase::Steady { talk: None }),
        &shiori_tx,
        vec![ResourceId::Fixed("resetballoonpositionbutton.caption")],
        reply_tx,
    );
    drop(shiori_tx);
    assert_eq!(
        reply_rx.recv().expect("応答は必ず 1 回返る"),
        vec![(
            ResourceId::Fixed("resetballoonpositionbutton.caption"),
            ResourceOutcome::Value("吹き出しを戻す".into())
        )]
    );
    assert_eq!(
        fake.join().expect("偽 SHIORI は panic しない"),
        "resetballoonpositionbutton.caption"
    );
}

/// 受信側が待ちを諦めて受信端を捨てていても落ちない。
#[test]
fn dropped_reply_receiver_does_not_panic() {
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (reply_tx, reply_rx) = reply_channel();
    drop(reply_rx);
    answer(
        &state_in(Phase::Idle),
        &shiori_tx,
        vec![ResourceId::Fixed("readmebutton.caption")],
        reply_tx,
    );
}

/// 照会の道で SHIORI の口が閉じていても、往復の失敗の記録は終了へ進むと書かない
/// （照会は失敗を返すだけ）。
#[test]
fn a_failed_round_trip_on_the_query_path_does_not_claim_termination() {
    use crate::schedule::log_capture::{capture, logged_once};
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    drop(shiori_rx);
    let (reply_tx, reply_rx) = reply_channel();
    let events = capture(|| {
        answer(
            &state_in(Phase::Steady { talk: None }),
            &shiori_tx,
            vec![ResourceId::Fixed("readmebutton.caption")],
            reply_tx,
        );
    });
    let logged = logged_once(&events, tracing::Level::ERROR, "shiori_send_failed");
    let message = logged.message.as_deref().unwrap_or_default();
    assert!(
        !message.contains("終了"),
        "照会の往復の失敗は終了を述べない: {message}"
    );
    let replied = reply_rx.recv().expect("応答は必ず 1 回返る");
    assert_eq!(replied.len(), 1);
    assert_eq!(replied[0].0, ResourceId::Fixed("readmebutton.caption"));
    assert!(
        matches!(replied[0].1, ResourceOutcome::Failed(_)),
        "その id の失敗として返る: {:?}",
        replied[0].1
    );
}

/// リソース許可表に無い id は、イベント許可表にあっても（`OnBoot`）SHIORI へ出さず、
/// その id だけが失敗になる（`error!` を 1 件）。
#[test]
fn an_event_id_is_refused_as_a_resource_without_a_round_trip() {
    use crate::schedule::log_capture::{capture, logged_once};
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        let mut seen = Vec::new();
        while let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() {
            let ShioriCall::Get { id, .. } = call else {
                panic!("リソース照会は GET");
            };
            seen.push(id.as_str().to_string());
            let _ = reply.send(ShioriOutcome::NoContent);
        }
        seen
    });
    let (reply_tx, reply_rx) = reply_channel();
    let events = capture(|| {
        answer(
            &state_in(Phase::Steady { talk: None }),
            &shiori_tx,
            vec![ResourceId::Fixed("OnBoot"), ResourceId::Fixed("username")],
            reply_tx,
        );
    });
    drop(shiori_tx);
    logged_once(&events, tracing::Level::ERROR, "resource_id_not_allowed");
    let replied = reply_rx.recv().expect("応答は必ず 1 回返る");
    assert!(
        matches!(&replied[0], (ResourceId::Fixed("OnBoot"), ResourceOutcome::Failed(why)) if why.contains("OnBoot")),
        "リソースでない id はその id だけ失敗になる: {:?}",
        replied[0]
    );
    assert_eq!(
        replied[1],
        (ResourceId::Fixed("username"), ResourceOutcome::NoContent)
    );
    assert_eq!(
        fake.join().expect("偽 SHIORI は panic しない"),
        vec!["username".to_string()],
        "リソースでない id は SHIORI へ出さない"
    );
}
